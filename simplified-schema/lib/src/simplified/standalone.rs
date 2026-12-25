//! Content-based standalone SimplifiedSchema document recognition.
//!
//! The public entry point [`parse_standalone_schema_document`] classifies a
//! YAML source string as a standalone SimplifiedSchema authoring document by
//! its **content** — not by filename, glob, or consumer discovery.
//!
//! ## Recognition
//!
//! Four envelopes are recognized, by content alone:
//!
//! - **Tagged**: a YAML mapping containing `kind: schema`.
//! - **YamlSchema**: a YAML mapping containing `kind: yaml-schema`.
//! - **NamespaceSchema**: a YAML mapping containing `kind: namespace-schema`,
//!   read by [`parse_namespace_schema_document`].
//! - **Pure** (informal): any other YAML mapping that has `$schema` and only
//!   keys [`StandaloneSchemaEnvelope::admits_top_level_key`] admits for it.
//!
//! ## Admission
//!
//! A recognized envelope is then **admitted** by validating it against its
//! definition, compiled into the library ([`crate::envelope`]): a tagged or
//! informal document against `schema.yaml`, a `yaml-schema` against
//! `yaml-schema.yaml`, a `namespace-schema` against `namespace-schema.yaml`. The definitions own every structural rule (closed key
//! set, a usable `$schema` or `types` present, `types` a mapping, metadata
//! types, no empty metadata or `types` table); this module keeps only the
//! rules that need the parsed document: category entry grammar, duplicate
//! and undeclared categories, and duplicate overloads. Metadata is read from
//! the admitted, softly converted copy, so a `description: 123` reads as
//! `"123"`.
//!
//! A host that has already validated a whole file against a definition it
//! selected reads it with [`parse_selected_standalone_schema_document`],
//! which skips admission and reads metadata from the host's accepted copy:
//! the selected definition is then the only judge of the file's shape.
//!
//! Only a document with a non-null `$schema` exports document properties
//! ([`StandaloneSchemaDocument::exports_schema`]); a tagged `types`-only
//! document, or one whose `$schema` is `null`, is a valid envelope that
//! serves named-type imports alone. A null optional carrier or metadata
//! field is read as absent.
//!
//! A separate `types` mapping supplies local names and named imports without
//! adding document properties. Otherwise mapping payload entries serve both
//! roles. A sequence export is a root-level schema union for whole-file use,
//! and a scalar export is a whole-file schema
//! reference. Every pure payload is parsed by the shared
//! [`parse_schema_declaration`](super::parse_schema_declaration) authority —
//! the same parser that classifies an inline `$schema` value — so reference
//! arms are syntax-checked and remote references rejected without I/O.
//!
//! Once an envelope is recognized, a malformed payload is a
//! [`SchemaError::SchemaDocument`] — the library never silently reinterprets
//! the document as ordinary YAML or raw JSON Schema. Text that is not YAML at
//! all is a [`SchemaError::SchemaDocument`] too, never a silent decline. A
//! payload or `types` definition the grammar rejects keeps the parser's typed
//! error as the `source` and its byte range in `source` text as the `span`.
//!
//! ## Side-effect freedom
//!
//! Classification, parsing, and suggestion linting perform no file reads,
//! shell execution, composition directive evaluation, or network access. The
//! caller supplies the source string; all work is in-memory.

use std::{ops::Range, path::{Path, PathBuf}};

use indexmap::IndexMap;
use serde_yaml_ng::Value as YamlValue;

use crate::errors::{CatalogFault, CatalogRelated, CatalogRule, CategorySite, NamespaceCategoryError, NamespaceCategoryReason, SchemaError};

use super::{
    Constraint, PropertyAtom, PropertyDef, SchemaDeclaration, SchemaShape, SchemaSourceMap, SchemaSourcePath,
    SchemaRoot, SchemaSpanKind, SuggestionLintProblem, TypeExpr, grammar::FIRST_OVERLOAD, lint_suggestions,
    signature::duplicate_overload, source::parse_standalone_schema_payload_with_source,
};

/// The content envelope used by a standalone SimplifiedSchema document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandaloneSchemaEnvelope {
    /// A document with `$schema`, an optional reusable `types` mapping, and
    /// optional `description` and `categories` metadata.
    Pure,
    /// A document containing `kind: schema`, `types`, and an optional export.
    Tagged,
    /// A document containing `kind: yaml-schema`: the definition of a YAML
    /// document kind. It always exports `$schema` and carries the same
    /// metadata and `types` namespace as [`Tagged`](Self::Tagged), but it is
    /// applied to documents by their `kind`, never referenced.
    YamlSchema,
    /// A document containing `kind: namespace-schema`: one host namespace
    /// (an expression global) declared for a host's catalog. It is never a
    /// `$schema` target or a `Name@file` import source, and its `types` are
    /// private to it.
    NamespaceSchema,
    /// A document containing `kind: expression-schema`: a callable catalog of
    /// value-producing expression signatures. It never exports `$schema`, is
    /// never a `$schema` target, trigger, or `Name@file` import source, and
    /// its `types` (callables and their helpers) are private to it.
    ExpressionSchema,
    /// A document containing `kind: mutation-schema`: a callable catalog of
    /// signature-backed lifecycle actions, private in the same way as
    /// [`ExpressionSchema`](Self::ExpressionSchema).
    MutationSchema,
}

impl StandaloneSchemaEnvelope {
    /// Whether this envelope admits `key` at the top level of its mapping.
    ///
    /// Every envelope admits `types`, `description`, and `categories`, every
    /// envelope but the two callable catalogs ([`Self::is_callable_catalog`])
    /// admits `$schema`, and every tagged one admits `kind`.
    /// [`Tagged`](Self::Tagged) also admits `name` and
    /// [`NamespaceSchema`](Self::NamespaceSchema) `namespace` and `extend`. Recognition and
    /// editor lexical claims read it to decide whether an untagged mapping is
    /// the informal envelope; a recognized envelope's keys are then judged by
    /// its definition ([`crate::envelope`]).
    pub fn admits_top_level_key(self, key: &str) -> bool {
        match key {
            "types" | "description" | "categories" => true,
            "$schema" => !self.is_callable_catalog(),
            "kind" => self != Self::Pure,
            "name" => self == Self::Tagged,
            "namespace" | "extend" => self == Self::NamespaceSchema,
            _ => false,
        }
    }

    /// The `kind` value that claims this envelope, `None` for the informal
    /// [`Pure`](Self::Pure) envelope.
    pub fn kind(self) -> Option<&'static str> {
        match self {
            Self::Pure => None,
            Self::Tagged => Some("schema"),
            Self::YamlSchema => Some("yaml-schema"),
            Self::NamespaceSchema => Some("namespace-schema"),
            Self::ExpressionSchema => Some("expression-schema"),
            Self::MutationSchema => Some("mutation-schema"),
        }
    }

    /// Whether this envelope is a callable catalog (`expression-schema` or
    /// `mutation-schema`): it describes callable signatures, so it exports
    /// no document schema and serves no named-type import.
    pub fn is_callable_catalog(self) -> bool {
        matches!(self, Self::ExpressionSchema | Self::MutationSchema)
    }

    /// The envelope's label in a refusal, such as ``"`kind: schema`"``.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pure => "informal schema",
            Self::Tagged => "`kind: schema`",
            Self::YamlSchema => "`kind: yaml-schema`",
            Self::NamespaceSchema => "`kind: namespace-schema`",
            Self::ExpressionSchema => "`kind: expression-schema`",
            Self::MutationSchema => "`kind: mutation-schema`",
        }
    }

    /// The top-level keys this envelope's definition allows, in authored
    /// order of the definition; the informal envelope's are the keys
    /// recognition admits.
    pub fn allowed_keys(self) -> &'static [&'static str] {
        match self {
            Self::Pure => &["$schema", "types", "description", "categories"],
            Self::Tagged => &["kind", "name", "description", "categories", "$schema", "types"],
            Self::YamlSchema => &["kind", "description", "categories", "$schema", "types"],
            Self::NamespaceSchema => &["kind", "namespace", "extend", "description", "categories", "$schema", "types"],
            Self::ExpressionSchema | Self::MutationSchema => &["kind", "description", "categories", "types"],
        }
    }
}

/// One entry of a schema document's `categories:` list, written
/// `Name` or `Name -> description`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaCategory {
    /// The trimmed text before `->`; case-sensitive.
    pub name: String,
    /// The trimmed text after `->`, which may span lines.
    pub description: Option<String>,
}

/// One entry of a `kind: namespace-schema` document's `categories:` list,
/// as authored: the [`SchemaCategory`] reading of the entry and where it is
/// written in [`NamespaceSchemaDocument::path`]'s text.
///
/// Serialized as a closed record with every key written (`description` is
/// `null` when absent): a prepared global catalog stores the list this way.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamespaceCategory {
    /// The trimmed text before `->`; case-sensitive.
    pub name: String,
    /// The trimmed text after `->`.
    #[serde(deserialize_with = "crate::shipped::present")]
    pub description: Option<String>,
    /// One-based line of the entry.
    pub line: usize,
    /// One-based byte column of the entry, as
    /// [`line_col_of_offset`](crate::line_col_of_offset) counts it.
    pub column: usize,
}

/// A parsed standalone SimplifiedSchema authoring document.
///
/// Produced by [`parse_standalone_schema_document`]. Carries the shared
/// [`SchemaDeclaration`] product for the envelope payload, structural source
/// map, the content envelope that claimed the document, and suggestion lint
/// problems with byte spans relative to `source`.
///
/// Candidate spans are byte ranges in the authoring source, and lint problems
/// retain those same authoring-document ranges. Parsing and linting perform no
/// file reads, shell, network, or composition operations.
#[derive(Debug, Clone, PartialEq)]
pub struct StandaloneSchemaDocument {
    /// Path of the authoring document supplied by the caller.
    pub path: PathBuf,
    /// Content envelope that claimed the document.
    pub envelope: StandaloneSchemaEnvelope,
    /// Whether the document has a usable `$schema` export (present and not
    /// `null`), and so can be the target of a document's `$schema`. A
    /// `types`-only document, including one whose `$schema` is `null`,
    /// serves named-type imports only.
    pub exports_schema: bool,
    /// The top-level `description` string, `None` when absent or `null`.
    pub description: Option<String>,
    /// The display label of a `types`-only `kind: schema` library, `None`
    /// when it declares none. It is never a reference: imports name the
    /// file by path.
    pub name: Option<String>,
    /// The shared declaration product for the envelope payload: an inline
    /// schema (mapping or root-union sequence) or a syntax-checked whole-file
    /// reference. Without an explicit export, a tagged `types` table is the payload.
    pub declaration: SchemaDeclaration,
    /// Structural authored spans for the parsed schema payload.
    pub source_map: SchemaSourceMap,
    /// Reusable definitions declared beside an exported `$schema`. These
    /// supply its local namespace without becoming document properties.
    pub local_types: Option<SchemaShape>,
    /// Authored spans of `local_types`, relative to that mapping's root.
    pub local_type_source_map: Option<SchemaSourceMap>,
    /// Invalid advisory suggestion metadata in declaration order.
    ///
    /// These are lint problems, not errors — the schema is still usable for
    /// validation and completion. See [`SuggestionLintProblem`].
    pub suggestion_lints: Vec<SuggestionLintProblem>,
    /// The envelope's `categories:` list in authored order, or `None`
    /// when the document declares none. A declared list (even `[]`) limits
    /// every `category(...)` in `types` to its names; without one any name is
    /// accepted.
    pub categories: Option<Vec<SchemaCategory>>,
}

impl StandaloneSchemaDocument {
    /// The namespace available to local references and named imports. An
    /// explicit `types` table is independent of the exported properties.
    pub fn named_types(&self) -> Option<&SchemaShape> {
        self.local_types.as_ref().or_else(|| match self.schema()? {
            SchemaRoot::Single(shape) => Some(shape),
            SchemaRoot::Union(_) => None,
        })
    }

    /// Authored spans of the table returned by [`Self::named_types`].
    pub fn named_type_source_map(&self) -> &SchemaSourceMap {
        self.local_type_source_map.as_ref().unwrap_or(&self.source_map)
    }

    /// Source locations for resolution, keeping exported properties and
    /// local types distinct when they share a name.
    pub fn resolution_source_map(&self) -> SchemaSourceMap {
        let Some(types) = &self.local_type_source_map else {
            return self.source_map.clone();
        };
        let mut map = SchemaSourceMap::default();
        map.extend_prefixed(&self.source_map, &SchemaSourcePath::root().property("$schema"));
        map.extend_prefixed(types, &SchemaSourcePath::root().property("types"));
        map
    }

    /// Borrows the parsed inline schema when the payload is a mapping or a
    /// root-union sequence; `None` when the payload is a whole-file reference.
    pub fn schema(&self) -> Option<&SchemaRoot> {
        match &self.declaration {
            SchemaDeclaration::Schema(schema) => Some(schema),
            SchemaDeclaration::Reference(_) => None,
        }
    }
}

/// Classifies, admits, and parses a standalone YAML SimplifiedSchema document.
///
/// Returns `Ok(None)` for ordinary YAML and raw JSON Schema documents
/// (including an untagged mapping with `$schema` and any key outside
/// `$schema`, `types`, `description`, and `categories`), and an error for text
/// that is not valid YAML. Once `kind: schema`, `kind: yaml-schema`, or the
/// informal key set claims a document, it is admitted against its definition
/// ([`crate::envelope`]) and malformed envelope content is returned as a
/// [`SchemaError::SchemaDocument`] instead of falling back to raw JSON Schema.
///
/// Every payload — mapping, root-union sequence, or whole-file reference
/// scalar — is parsed by the shared
/// [`parse_schema_declaration`](super::parse_schema_declaration) authority, so
/// reference arms are syntax-checked and HTTP(S) references rejected without
/// I/O.
///
/// ## Errors versus lint
///
/// Text that is not valid YAML, an envelope its definition rejects (located
/// at the definition's first problem), a malformed `categories` entry or an
/// undeclared category, two overloads with one binding contract in `types`,
/// an unparseable SimplifiedSchema payload, and an invalid or remote
/// reference return `Err(SchemaError::SchemaDocument)`. When an unquoted
/// `{{ … }}` value is proven to be why the text does not decode or has a
/// non-string key, the message is the "quote the slot" hint and the span is
/// that value.
/// Invalid `suggest(...)` candidates
/// within a valid envelope are returned as
/// [`StandaloneSchemaDocument::suggestion_lints`] — they are lint data, not
/// errors.
///
/// A payload or `types` definition the parser rejects keeps that typed error
/// (usually [`SchemaError::Grammar`], whose own span is relative to the type
/// string) as the `SchemaDocument` `source`, and its byte range in `source`
/// as the `span`. A failure to lint a valid payload keeps its typed cause
/// without a span.
///
/// ## Side-effect freedom
///
/// Performs no file reads, shell execution, composition directive evaluation,
/// or network access. The caller supplies `source`; all work is in-memory.
pub fn parse_standalone_schema_document(
    source: &str,
    path: impl AsRef<Path>,
) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    parse_standalone(source, path.as_ref(), Admission::Required(crate::shipped::PreparationMode::Runtime))
}

/// [`parse_standalone_schema_document`] admitted against the envelope
/// definitions `mode` prepares with: the process's loaded definitions, or a
/// generation's freshly prepared ones.
///
/// ## Errors
///
/// As [`parse_standalone_schema_document`].
pub fn parse_standalone_schema_document_with_mode(
    source: &str,
    path: impl AsRef<Path>,
    mode: crate::shipped::PreparationMode<'_>,
) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    parse_standalone(source, path.as_ref(), Admission::Required(mode))
}

/// [`parse_standalone_schema_document`] admitted without its top-level keys
/// `aside`, which the caller admitted itself and the compiled envelope
/// definition does not declare: a format 4 registration member's
/// `list-rendering`, whose shape `member_envelope` judges. The keys set
/// aside take no part in the document's meaning; every other key is
/// admitted as written.
///
/// ## Errors
///
/// As [`parse_standalone_schema_document`].
pub fn parse_standalone_schema_document_setting_aside(
    source: &str,
    path: impl AsRef<Path>,
    aside: &[&str],
) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    parse_standalone(source, path.as_ref(), Admission::SettingAside(crate::shipped::PreparationMode::Runtime, aside))
}

/// [`parse_standalone_schema_document`] for a document whose shape a selected
/// definition already accepted, so it is not admitted again: `accepted` is
/// that document as the definition accepted it (softly converted), and the
/// metadata the library interprets (`categories`) is read from it. Keys the
/// library does not interpret are ignored.
///
/// A host that validates a whole `kind: schema` or `kind: yaml-schema` file
/// against a definition it selected (which may be an edited copy of the
/// compiled-in one) reads the file's meaning with this, so the compiled
/// envelope never judges the shape a second time. Every direct load (the
/// [`SimplifiedSchema`](crate::SimplifiedSchema) factories, `$schema`
/// targets, `Name@file` imports) still admits against the compiled
/// definitions.
///
/// ## Errors
///
/// As [`parse_standalone_schema_document`], without the envelope's admission:
/// text that is not valid YAML, a payload or `types` definition the grammar
/// rejects, a malformed `categories` entry or an undeclared category, and two
/// overloads with one binding contract. A carrier or metadata value of a
/// shape the library cannot read (a `types` that is not a mapping,
/// `categories` that is not a list of strings, neither `$schema` nor `types`)
/// is an error too, since its meaning cannot be checked.
pub fn parse_selected_standalone_schema_document(
    source: &str,
    path: impl AsRef<Path>,
    accepted: &serde_json::Value,
) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    parse_standalone(source, path.as_ref(), Admission::Selected(accepted))
}

/// [`parse_standalone_schema_document`] without admission: only the library's
/// own envelope definitions are read this way, to bootstrap the definitions
/// every other document is admitted against.
pub(crate) fn parse_standalone_unadmitted(source: &str, path: &Path) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    parse_standalone(source, path, Admission::Skip)
}

#[derive(Clone, Copy)]
enum Admission<'a> {
    /// Admitted against the compiled definition, as `mode` prepares it.
    Required(crate::shipped::PreparationMode<'a>),
    /// [`Self::Required`] without the listed top-level keys.
    SettingAside(crate::shipped::PreparationMode<'a>, &'a [&'a str]),
    /// Already accepted by a selected definition, as this value.
    Selected(&'a serde_json::Value),
    /// Read as written: the bootstrap of the compiled definitions.
    Skip,
}

fn parse_standalone(
    source: &str,
    path: &Path,
    admission: Admission<'_>,
) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    let Some(recognized) = recognize_standalone(source).map_err(|undecoded| SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: undecoded.message,
        source: None,
        span: undecoded.span,
        parser_message: undecoded.parser_message,
    })?
    else {
        return Ok(None);
    };
    // Metadata comes from the admitted (softly converted) copy; the payload
    // carriers (`$schema`, `types`) are never converted, so reading them from
    // the original is reading the admitted value.
    let metadata = match admission {
        Admission::Required(mode) | Admission::SettingAside(mode, _) => {
            let aside = match admission {
                Admission::SettingAside(_, aside) => aside,
                _ => &[],
            };
            let admitted = crate::envelope::admit_recognized_setting_aside(&recognized, source, path, mode, aside)?;
            if !admitted.problems.is_empty() {
                return Err(rejected_envelope(&recognized, source, path, &admitted));
            }
            std::borrow::Cow::Owned(admitted.value)
        }
        Admission::Selected(accepted) => std::borrow::Cow::Borrowed(accepted),
        Admission::Skip => std::borrow::Cow::Owned(crate::envelope::document_json(&recognized, path)?),
    };
    let envelope = recognized.envelope;
    check_written_labels(&recognized, source, path)?;
    let name = match envelope {
        StandaloneSchemaEnvelope::Tagged => metadata.get("name").and_then(serde_json::Value::as_str).map(str::to_string),
        _ => None,
    };
    let payload_key = recognized.payload_key();
    let Some(payload) = recognized.payload() else {
        return Err(schema_document_error(path, "the envelope has neither a `$schema` nor a `types` value"));
    };
    let description = metadata.get("description").and_then(serde_json::Value::as_str).map(str::to_string);
    let checks = DocumentChecks {
        path,
        callable: envelope.is_callable_catalog(),
        namespace: envelope == StandaloneSchemaEnvelope::NamespaceSchema,
    };
    let mut parsed = parse_standalone_schema_payload_with_source(payload, source, payload_key)
        .map_err(|failure| checks.payload_failure(failure, "invalid SimplifiedSchema payload"))?;
    let local = if payload_key == "$schema" {
        recognized
            .local_types()
            .map(|value| parse_standalone_schema_payload_with_source(value, source, "types"))
            .transpose()
            .map_err(|failure| failure.into_document_error(path, "invalid named types"))?
    } else {
        None
    };
    let (local_types, local_type_source_map) = match local {
        Some(parsed) => match parsed.value {
            SchemaDeclaration::Schema(SchemaRoot::Single(shape)) => (Some(shape), Some(parsed.source_map)),
            // Admission, or the selected definition, rejects every other carrier.
            _ => return Err(schema_document_error(path, "`types` is not a mapping of named types")),
        },
        None => (None, None),
    };
    let categories = metadata
        .get("categories")
        .filter(|value| !value.is_null())
        .map(|value| checks.categories(source, value))
        .transpose()?;
    // Only a `types` table is checked as one; `$schema` entries are document
    // properties, never overloads or categorized types.
    // A namespace's annotations are checked against its list by its full
    // preparation, over the effective schema and its unused local types.
    let named_categories = if checks.namespace { None } else { categories.as_deref() };
    if let SchemaDeclaration::Schema(SchemaRoot::Single(shape)) = &parsed.value
        && payload_key == "types"
    {
        checks.named_types(shape, &parsed.source_map, named_categories)?;
    }
    if let (Some(shape), Some(map)) = (&local_types, &local_type_source_map) {
        checks.named_types(shape, map, named_categories)?;
    }
    let mut suggestion_lints = match &mut parsed.value {
        SchemaDeclaration::Schema(schema) => {
            lint_suggestions(schema).map_err(|error| SchemaError::SchemaDocument {
                path: path.to_path_buf(),
                message: format!("could not lint SimplifiedSchema payload: {error}"),
                source: Some(Box::new(error)),
                span: None,
                parser_message: None,
            })?
        }
        // A whole-file reference carries no suggestion metadata to lint.
        SchemaDeclaration::Reference(_) => Vec::new(),
    };
    if let Some(shape) = &local_types {
        suggestion_lints.extend(lint_suggestions(&SchemaRoot::Single(shape.clone()))?);
    }
    Ok(Some(StandaloneSchemaDocument {
        path: path.to_path_buf(),
        envelope,
        exports_schema: payload_key == "$schema",
        description,
        name,
        declaration: parsed.value,
        source_map: parsed.source_map,
        local_types,
        local_type_source_map,
        suggestion_lints,
        categories,
    }))
}

/// A YAML document whose content claims a standalone schema envelope.
pub(crate) struct RecognizedStandalone {
    /// The whole document, a mapping.
    document: YamlValue,
    pub(crate) envelope: StandaloneSchemaEnvelope,
}

impl RecognizedStandalone {
    /// The envelope key holding the payload: `$schema` when it carries a
    /// value, `types` otherwise. A null carrier is an absent one, so a
    /// tagged `$schema: null` beside a `types` table reads as `types`-only.
    pub(super) fn payload_key(&self) -> &'static str {
        if self.carrier("$schema").is_some() { "$schema" } else { "types" }
    }

    pub(crate) fn mapping(&self) -> &serde_yaml_ng::Mapping {
        self.document.as_mapping().expect("recognition requires a mapping document")
    }

    /// The payload value; `None` for an envelope with no usable `$schema`
    /// or `types` carrier, which admission rejects.
    pub(super) fn payload(&self) -> Option<&YamlValue> {
        self.carrier(self.payload_key())
    }

    /// The named types beside an exported `$schema`; a null `types` is
    /// absent.
    pub(super) fn local_types(&self) -> Option<&YamlValue> {
        (self.payload_key() == "$schema").then(|| self.carrier("types")).flatten()
    }

    /// The value of carrier `key`, unless it is missing or null.
    fn carrier(&self, key: &str) -> Option<&YamlValue> {
        self.mapping().get(key).filter(|value| !value.is_null())
    }
}

/// Loads `source` with admitted numbers and decides which envelope, if any,
/// claims it.
///
/// `Ok(None)` is an ordinary document (not a mapping, or no envelope claims
/// it). `Err` is text that is not YAML; when an unquoted `{{ … }}` value is
/// what broke it ([`crate::slots::decode_error_slot`]), its message is the
/// "quote the slot" hint, located at that value. Recognition
/// reads only `kind` and the key set; whether the envelope is well formed is
/// admission's question ([`crate::envelope`]), and the payload is not parsed
/// here.
pub(crate) fn recognize_standalone(source: &str) -> Result<Option<RecognizedStandalone>, UndecodedSource> {
    // Numbers are admitted here too, so a schema file's numbers follow the
    // same rules whichever loader reads the file first.
    // Preserve caller offsets in the source map, but skip the byte-order mark
    // when decoding YAML, as the whole-document loader does.
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);
    let offset = source.len() - body.len();
    let document: YamlValue = crate::numeric::load_admitted_yaml(body).map_err(|error| {
        // The loader's mark (a duplicate key, the parser's location, or a
        // second document's start), as the whole-document loader reports it.
        let at = crate::yaml_documents::load::load_error_start(
            body,
            &error,
            crate::yaml_documents::load::duplicate_marks(body, &error),
        )
        .map(|start| {
            let start = (start + offset).min(source.len());
            start..start
        });
        if crate::numeric::is_yaml_admission_error(&error) {
            return UndecodedSource { message: error.to_string(), span: at, parser_message: None };
        }
        let slot = error
            .location()
            .and_then(|location| crate::slots::decode_error_slot(source, location.line()));
        match slot {
            Some(slot) => UndecodedSource { message: crate::slots::quote_the_slot_message(source, &slot), span: Some(slot), parser_message: None },
            None => UndecodedSource { message: format!("not valid YAML: {error}"), span: at, parser_message: Some(error.to_string()) },
        }
    })?;
    let Some(map) = document.as_mapping() else {
        return Ok(None);
    };
    let envelope = match map.get("kind").and_then(YamlValue::as_str) {
        Some("schema") => StandaloneSchemaEnvelope::Tagged,
        Some("yaml-schema") => StandaloneSchemaEnvelope::YamlSchema,
        Some("namespace-schema") => StandaloneSchemaEnvelope::NamespaceSchema,
        Some("expression-schema") => StandaloneSchemaEnvelope::ExpressionSchema,
        Some("mutation-schema") => StandaloneSchemaEnvelope::MutationSchema,
        // An informal document is claimed only by a usable `$schema`; with a
        // null one it is ordinary YAML, as with none.
        _ if map.get("$schema").is_some_and(|value| !value.is_null())
            && map
                .keys()
                .all(|key| key.as_str().is_some_and(|key| StandaloneSchemaEnvelope::Pure.admits_top_level_key(key))) =>
        {
            StandaloneSchemaEnvelope::Pure
        }
        _ => return Ok(None),
    };
    Ok(Some(RecognizedStandalone { document, envelope }))
}

/// Why [`recognize_standalone`] could not decode a document.
pub(crate) struct UndecodedSource {
    pub(crate) message: String,
    /// The authored value the message points at, when it names one.
    pub(crate) span: Option<crate::span::SourceSpan>,
    /// The YAML parser's own words, when the text is not YAML.
    pub(crate) parser_message: Option<String>,
}

impl From<UndecodedSource> for String {
    fn from(undecoded: UndecodedSource) -> Self {
        undecoded.message
    }
}

/// The envelope `source` claims, read leniently on an error path: a target
/// or import naming a `kind: yaml-schema` or `kind: namespace-schema` file is
/// refused for its kind even when its envelope is malformed.
pub(crate) fn claimed_envelope(source: &str) -> Option<StandaloneSchemaEnvelope> {
    recognize_standalone(source).ok().flatten().map(|recognized| recognized.envelope)
}

/// The error for an envelope its definition rejects, in this order:
///
/// 1. A problem with the envelope itself — an unknown key, metadata of the
///    wrong shape, a missing payload — at its authored position.
/// 2. Otherwise a payload definition the parser rejects: it fails the
///    definition's `schema` check too, and the parser's error locates the
///    rejected token inside the type string.
/// 3. Otherwise the payload carrier's own problem (`types: {}`,
///    `types: [a, b]`).
fn rejected_envelope(
    recognized: &RecognizedStandalone,
    source: &str,
    path: &Path,
    admitted: &crate::envelope::EnvelopeAdmission,
) -> SchemaError {
    if let Some(error) = admitted.envelope_error(path, source) {
        return error;
    }
    let map = recognized.mapping();
    for key in ["$schema", "types"] {
        if let Some(value) = map.get(key).filter(|value| !value.is_null())
            // A `types` that is not a mapping is wrong as a whole; its
            // entries are not definitions to blame.
            && (key != "types" || value.is_mapping())
            && let Err(failure) = parse_standalone_schema_payload_with_source(value, source, key)
            // Deeper than the carrier itself: inside one of its definitions.
            && failure.path.segments().len() > 1
        {
            // As when admitted: `types` beside an export is the named-type
            // table; without one it is the payload.
            let context = if key == recognized.payload_key() { "invalid SimplifiedSchema payload" } else { "invalid named types" };
            let checks = DocumentChecks {
                path,
                callable: recognized.envelope.is_callable_catalog(),
                namespace: recognized.envelope == StandaloneSchemaEnvelope::NamespaceSchema,
            };
            return checks.payload_failure(failure, context);
        }
    }
    admitted.to_error(path, source)
}

/// Locates checks that need the complete declaration table or metadata list.
struct DocumentChecks<'a> {
    path: &'a Path,
    callable: bool,
    /// The document is a namespace, whose list faults are typed
    /// [`SchemaError::NamespaceCategory`] failures.
    namespace: bool,
}

impl DocumentChecks<'_> {
    /// `fault` is the verdict a callable catalog reports; an ordinary schema
    /// document keeps the message alone.
    fn error(
        &self,
        fault: Box<CatalogFault>,
        message: String,
        span: Option<Range<usize>>,
        related: Vec<CatalogRelated>,
    ) -> SchemaError {
        let path = self.path.to_path_buf();
        if self.callable {
            SchemaError::CallableCatalog { path, message, span, related, fault }
        } else {
            SchemaError::SchemaDocument { path, message, source: None, span, parser_message: None }
        }
    }

    fn payload_failure(&self, failure: super::LocatedDefinitionFailure, context: &str) -> SchemaError {
        if self.callable && !failure.related.is_empty() {
            let span = failure.authored_span.or(failure.value_span);
            let related = failure.related.into_iter().map(|entry| self.related(entry.message, Some(entry.span))).collect();
            let mut fault = CatalogRule::Grammar.fault();
            fault.grammar = failure.error.grammar_fault().cloned().map(Box::new);
            self.error(fault, failure.error.to_string(), span, related)
        } else {
            failure.into_document_error(self.path, context)
        }
    }

    fn related(&self, message: String, span: Option<Range<usize>>) -> CatalogRelated {
        CatalogRelated { message, file: self.path.to_path_buf(), span }
    }

    /// A selected definition may admit forms the category reader still refuses.
    fn categories(&self, source: &str, value: &serde_json::Value) -> Result<Vec<SchemaCategory>, SchemaError> {
        let Some(entries) = value.as_array() else {
            return Err(self.error(CatalogRule::CategoriesShape.fault(), "`categories` is not a list of category entries".into(), top_level_value_span(source, "categories"), Vec::new()));
        };
        let span = |positions: &crate::PositionMap, index: usize, offset| {
            let key = crate::yaml_documents::locating_problem(&["categories".to_string(), index.to_string()]);
            positions.byte_range(&key).map(|range| range.start + offset..range.end + offset)
        };
        let mut categories: Vec<SchemaCategory> = Vec::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let at = |fault: Box<CatalogFault>, message: String, first: Option<usize>| {
                let body = source.strip_prefix('\u{feff}').unwrap_or(source);
                let offset = source.len() - body.len();
                let positions = crate::PositionMap::deferred(std::sync::Arc::from(body));
                if self.namespace
                    && let Some(reason) = namespace_reason(&fault)
                {
                    let site = |index: usize| {
                        CategorySite::at(self.path, format!("categories[{index}]"), Some(source), span(&positions, index, offset))
                    };
                    let related = first.map(site).into_iter().collect();
                    return SchemaError::NamespaceCategory(Box::new(NamespaceCategoryError { reason, site: site(index), related }));
                }
                let related = first
                    .map(|first| self.related("the earlier category is declared here".into(), span(&positions, first, offset)))
                    .into_iter()
                    .collect();
                self.error(fault, format!("`categories[{index}]`: {message}"), span(&positions, index, offset), related)
            };
            let Some(text) = entry.as_str() else {
                return Err(at(CatalogRule::CategoryEntryShape.fault(), "a category entry is not a string".into(), None));
            };
            let (name, description) = match text.split_once("->") {
                Some((name, description)) => {
                    let description = description.trim();
                    if description.is_empty() {
                        return Err(at(CatalogRule::CategoryDescription.fault(), "`->` must be followed by a description".into(), None));
                    }
                    (name.trim(), Some(description.to_string()))
                }
                None => (text.trim(), None),
            };
            if name.is_empty() {
                return Err(at(CatalogRule::CategoryBlank.fault(), "a category name cannot be blank".into(), None));
            }
            if let Some(first) = categories.iter().position(|category| category.name == name) {
                return Err(at(CatalogRule::DuplicateCategory.named(name), format!(
                    "duplicate category `{name}` (first declared at `categories[{first}]`)"
                ), Some(first)));
            }
            categories.push(SchemaCategory {
                name: name.to_string(),
                description,
            });
        }
        Ok(categories)
    }

    /// Checks categories and binding contracts after local references resolve.
    fn named_types(
        &self,
        types: &SchemaShape,
        map: &SchemaSourceMap,
        categories: Option<&[SchemaCategory]>,
    ) -> Result<(), SchemaError> {
        let named: &IndexMap<String, PropertyDef> = &types.properties;
        for (name, def) in named {
            let path = SchemaSourcePath::root().property(name);
            let definition_span = |arm: Option<usize>| {
                let arm_path = arm.map_or_else(|| path.clone(), |arm| path.union_arm(arm));
                map.spans(&arm_path, SchemaSpanKind::Atom).first()
                    .or_else(|| map.spans(&arm_path, SchemaSpanKind::Definition).first())
                    .or_else(|| map.spans(&path, SchemaSpanKind::Definition).first())
                    .cloned()
            };
            if let PropertyDef::Union(arms) = def
                && let Some((first, later, message)) = duplicate_overload(arms, Some(named))
            {
                return Err(self.error(
                    CatalogRule::DuplicateOverload.named(name.as_str()),
                    format!("`types.{name}`: {message}"),
                    definition_span(Some(later)),
                    vec![self.related(FIRST_OVERLOAD.into(), definition_span(Some(first)))],
                ));
            }
            let Some(categories) = categories else { continue };
            let arms = match def {
                PropertyDef::Single(atom) => std::slice::from_ref(atom),
                PropertyDef::Union(arms) => arms.as_slice(),
            };
            for (index, arm) in arms.iter().enumerate() {
                let mut undeclared = None;
                visit_atom(arm, &mut |atom| {
                    for constraint in atom.constraints.iter().chain(&atom.array_constraints) {
                        if let Constraint::Category(category) = constraint
                            && undeclared.is_none()
                            && !categories.iter().any(|declared| declared.name == category.as_str())
                        {
                            undeclared = Some(category.clone());
                        }
                    }
                });
                if let Some(category) = undeclared {
                    return Err(self.error(
                        CatalogRule::UndeclaredCategory.named(name.as_str()).other(category.as_str()),
                        format!("`types.{name}`: category `{category}` is not declared in `categories:`"),
                        definition_span(matches!(def, PropertyDef::Union(_)).then_some(index)),
                        Vec::new(),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// The namespace reading of a list entry's catalog fault; `None` for a
/// shape fault, which envelope admission reports first.
fn namespace_reason(fault: &CatalogFault) -> Option<NamespaceCategoryReason> {
    Some(match fault.rule {
        CatalogRule::CategoryBlank => NamespaceCategoryReason::BlankName,
        CatalogRule::CategoryDescription => NamespaceCategoryReason::BlankDescription,
        CatalogRule::DuplicateCategory => NamespaceCategoryReason::DuplicateName { name: fault.name.clone()? },
        _ => return None,
    })
}

/// The byte range, in `source`, of the `index`th `categories:` entry.
pub(crate) fn category_entry_span(source: &str, index: usize) -> Option<Range<usize>> {
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);
    let offset = source.len() - body.len();
    let positions = crate::PositionMap::deferred(std::sync::Arc::from(body));
    let key = crate::yaml_documents::locating_problem(&["categories".to_string(), index.to_string()]);
    positions.byte_range(&key).map(|range| range.start + offset..range.end + offset)
}

/// Calls `visit` with every atom of `def`, including those nested in inline
/// objects, unions, tuples, and function signatures.
pub(crate) fn visit_def(def: &PropertyDef, visit: &mut impl FnMut(&PropertyAtom)) {
    match def {
        PropertyDef::Single(atom) => visit_atom(atom, visit),
        PropertyDef::Union(arms) => arms.iter().for_each(|atom| visit_atom(atom, visit)),
    }
}

pub(crate) fn visit_atom(atom: &PropertyAtom, visit: &mut impl FnMut(&PropertyAtom)) {
    visit(atom);
    match &atom.ty {
        TypeExpr::InlineObject(shape) => shape
            .properties
            .values()
            .chain(shape.pattern_keys.iter().map(|pattern| &pattern.def))
            .for_each(|def| visit_def(def, visit)),
        TypeExpr::Union(arms) => arms.iter().for_each(|atom| visit_atom(atom, visit)),
        TypeExpr::Tuple(tuple) => {
            tuple.elements.iter().for_each(|element| visit_def(&element.def, visit));
            if let Some(spread) = &tuple.spread {
                visit_atom(spread, visit);
            }
        }
        TypeExpr::Function(function) => {
            function
                .parameters
                .as_slice()
                .iter()
                .for_each(|parameter| visit_def(&parameter.def, visit));
            visit_def(&function.returns, visit);
        }
        TypeExpr::Primitive(_) | TypeExpr::Imported { .. } | TypeExpr::Ref(_) | TypeExpr::Slot(_) => {}
    }
}

/// Refuses the written forms of the labels and local tables the library
/// reads exactly, which the definitions cannot refuse because an optional
/// property admits `null`: a `name` on a `kind: schema` document must be a
/// string, a namespace schema's `description` and `types` are not `null`,
/// and a callable catalog's `description`, `categories`, `types`, and each
/// `types` entry are not `null`, and its written `description` and category
/// entries are strings (never converted, whichever definition judged the
/// shape). Located at the authored value.
fn check_written_labels(recognized: &RecognizedStandalone, source: &str, path: &Path) -> Result<(), SchemaError> {
    let map = recognized.mapping();
    let refused = |key: &str, message: String| SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: format!("`{key}`: {message}"),
        source: None,
        span: top_level_value_span(source, key),
        parser_message: None,
    };
    match recognized.envelope {
        StandaloneSchemaEnvelope::Tagged => match map.get("name") {
            None | Some(YamlValue::String(_)) => Ok(()),
            Some(other) => Err(refused("name", format!("must be a kebab-case string, got {}", yaml_kind(other)))),
        },
        StandaloneSchemaEnvelope::NamespaceSchema => {
            for key in ["description", "types"] {
                if map.get(key).is_some_and(YamlValue::is_null) {
                    return Err(refused(key, "must not be null; omit it instead".into()));
                }
            }
            Ok(())
        }
        StandaloneSchemaEnvelope::ExpressionSchema | StandaloneSchemaEnvelope::MutationSchema => {
            for key in ["description", "categories", "types"] {
                if map.get(key).is_some_and(YamlValue::is_null) {
                    let message = if key == "description" { "must not be null; omit it instead" } else { "must not be null" };
                    return Err(refused(key, message.into()));
                }
            }
            // Strict on every path, a host's selected (soft) definition
            // included: written metadata is never converted.
            if let Some(description) = map.get("description").filter(|value| !value.is_string()) {
                return Err(refused("description", format!("must be a string, got {}", yaml_kind(description))));
            }
            if let Some(entries) = map.get("categories").and_then(YamlValue::as_sequence)
                && let Some((index, entry)) = entries.iter().enumerate().find(|(_, entry)| !entry.is_string())
            {
                let positions = crate::PositionMap::deferred(std::sync::Arc::from(source));
                let problem = crate::yaml_documents::locating_problem(&["categories".to_string(), index.to_string()]);
                return Err(SchemaError::SchemaDocument {
                    path: path.to_path_buf(),
                    message: format!("`categories[{index}]`: a category entry must be a string, got {}", yaml_kind(entry)),
                    source: None,
                    span: positions.byte_range(&problem),
                    parser_message: None,
                });
            }
            // A bare null entry declares nothing; the null type is the
            // quoted string `"null"`.
            if let Some(types) = map.get("types").and_then(YamlValue::as_mapping) {
                for (name, value) in types {
                    if value.is_null() {
                        let name = name.as_str().map_or_else(|| format!("{name:?}"), str::to_string);
                        let positions = crate::PositionMap::deferred(std::sync::Arc::from(source));
                        let problem = crate::yaml_documents::locating_problem(&["types".to_string(), name.clone()]);
                        return Err(SchemaError::SchemaDocument {
                            path: path.to_path_buf(),
                            message: format!(
                                "`types.{name}`: an entry cannot be null; declare a callable or a helper type (write `\"null\"` for the null type)"
                            ),
                            source: None,
                            span: positions.byte_range(&problem),
                            parser_message: None,
                        });
                    }
                }
            }
            Ok(())
        }
        StandaloneSchemaEnvelope::Pure | StandaloneSchemaEnvelope::YamlSchema => Ok(()),
    }
}

/// The byte range, in `source`, of top-level key `key`'s value, cut to its
/// first line; `None` when the text cannot be located.
pub(crate) fn top_level_value_span(source: &str, key: &str) -> Option<crate::span::SourceSpan> {
    let positions = crate::PositionMap::deferred(std::sync::Arc::from(source));
    let range = positions.byte_range(&crate::yaml_documents::locating_problem(&[key.to_string()]))?;
    let text = &source[range.clone()];
    Some(match text.find(['\n', '\r']) {
        Some(newline) => range.start..range.start + text[..newline].trim_end().len(),
        None => range,
    })
}

/// The YAML type name `value` is shown as in a refusal.
pub(crate) fn yaml_kind(value: &YamlValue) -> &'static str {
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

/// A parsed `kind: namespace-schema` document: one host namespace, read
/// passively for a host's global catalog.
///
/// Its `$schema` is the namespace's value, always one object, and its
/// `types` are private to it: no other file can import them, and the file
/// is never a `$schema` target. Reserved-name checks on
/// [`namespace`](Self::namespace) belong to the host.
#[derive(Debug, Clone, PartialEq)]
pub struct NamespaceSchemaDocument {
    /// Path of the document supplied by the caller; the import base and
    /// diagnostic origin of the payload.
    pub path: PathBuf,
    /// The declared global, exactly as written.
    pub namespace: String,
    /// Whether the file extends an existing root (`extend: true`) instead of
    /// declaring a new global. Omitted and `false` are both an ordinary
    /// declaration; which roots a host may extend is the host's rule.
    pub extend: bool,
    /// The top-level `description`.
    pub description: Option<String>,
    /// The `$schema` object, unresolved; empty for `$schema: {}`.
    pub schema: SchemaShape,
    /// Authored spans of `schema`, relative to the `$schema` mapping.
    pub source_map: SchemaSourceMap,
    /// The file's private named types, `None` when it declares none.
    pub local_types: Option<SchemaShape>,
    /// Authored spans of `local_types`, relative to the `types` mapping.
    pub local_type_source_map: Option<SchemaSourceMap>,
    /// The `categories:` list in authored order, `None` when it is omitted
    /// or `null`, which leaves category names unrestricted. Every entry is
    /// a written string with a nonblank, unique trimmed name; whether the
    /// schema's annotations name them is checked by the namespace's full
    /// preparation ([`crate::resolve::prepare_namespace_document`]).
    pub categories: Option<Vec<NamespaceCategory>>,
}

/// Admits and parses a `kind: namespace-schema` document against
/// `namespace-schema.yaml`.
///
/// `Ok(None)` when `source` does not claim `kind: namespace-schema`.
///
/// ## Errors
///
/// As [`parse_standalone_schema_document`]: text that is not YAML, an
/// envelope its definition rejects (a missing `namespace` or `$schema`, a
/// `$schema` that is not a mapping, an unknown key), a `description` or
/// `types` written as `null`, an `extend` written as anything but a YAML
/// boolean (located at its value), and a payload or `types` definition the
/// grammar rejects.
///
/// ## Side-effect freedom
///
/// Reads no files and resolves no imports.
pub fn parse_namespace_schema_document(
    source: &str,
    path: impl AsRef<Path>,
) -> Result<Option<NamespaceSchemaDocument>, SchemaError> {
    parse_namespace_schema_document_with_mode(source, path, crate::shipped::PreparationMode::Runtime)
}

/// [`parse_namespace_schema_document`] admitted against the envelope
/// definitions `mode` prepares with: the process's loaded definitions, or a
/// generation's freshly prepared ones.
///
/// ## Errors
///
/// As [`parse_namespace_schema_document`].
pub fn parse_namespace_schema_document_with_mode(
    source: &str,
    path: impl AsRef<Path>,
    mode: crate::shipped::PreparationMode<'_>,
) -> Result<Option<NamespaceSchemaDocument>, SchemaError> {
    let path = path.as_ref();
    if claimed_envelope(source) != Some(StandaloneSchemaEnvelope::NamespaceSchema) {
        // Text that is not YAML is reported as the standalone parser does.
        return parse_standalone_schema_document_with_mode(source, path, mode).map(|_| None);
    }
    let Some(recognized) = recognize_standalone(source).ok().flatten() else {
        return Ok(None);
    };
    let Some(document) = parse_standalone_schema_document_with_mode(source, path, mode)? else {
        return Ok(None);
    };
    let StandaloneSchemaDocument { declaration, source_map, local_types, local_type_source_map, description, categories, .. } =
        document;
    let categories = categories.map(|categories| {
        categories
            .into_iter()
            .enumerate()
            .map(|(index, SchemaCategory { name, description })| {
                let (line, column) =
                    category_entry_span(source, index).map_or((0, 0), |span| crate::line_col_of_offset(source, span.start));
                NamespaceCategory { name, description, line, column }
            })
            .collect()
    });
    // The definition's `schema(required)` admits a reference or a root union
    // too; `schema(mapping)` would read the value as a table of named types.
    let SchemaDeclaration::Schema(SchemaRoot::Single(schema)) = declaration else {
        return Err(SchemaError::SchemaDocument {
            path: path.to_path_buf(),
            message: "`$schema`: a namespace's value must be written as one mapping, not a reference or a list".into(),
            source: None,
            span: top_level_value_span(source, "$schema"),
            parser_message: None,
        });
    };
    // Admission converts a number to text; a namespace is compared exactly,
    // so only a written string is one.
    let Some(YamlValue::String(namespace)) = recognized.mapping().get("namespace") else {
        return Err(SchemaError::SchemaDocument {
            path: path.to_path_buf(),
            message: "`namespace`: must be a string".into(),
            source: None,
            span: top_level_value_span(source, "namespace"),
            parser_message: None,
        });
    };
    // Soft admission converts `"true"` to a boolean and an optional property
    // admits `null`; the mode is read exactly, so only a written YAML
    // boolean is one.
    let extend = match recognized.mapping().get("extend") {
        None => false,
        Some(YamlValue::Bool(extend)) => *extend,
        Some(other) => {
            return Err(SchemaError::SchemaDocument {
                path: path.to_path_buf(),
                message: format!("`extend`: must be `true` or `false`, got {}; omit it for an ordinary declaration", yaml_kind(other)),
                source: None,
                span: top_level_value_span(source, "extend"),
                parser_message: None,
            });
        }
    };
    Ok(Some(NamespaceSchemaDocument {
        path: path.to_path_buf(),
        namespace: namespace.clone(),
        extend,
        description,
        schema,
        source_map,
        local_types,
        local_type_source_map,
        categories,
    }))
}

fn schema_document_error(path: &Path, message: impl Into<String>) -> SchemaError {
    SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: message.into(),
        source: None,
        span: None,
        parser_message: None,
    }
}
