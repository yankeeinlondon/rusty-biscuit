//! The stored forms of a file's declaration records and diagnostics, and the
//! value types every section shares (spans, symbol references, JSON trees).
//!
//! Every type here is positional: each field is always written, in
//! declaration order, because postcard is not self-describing. A record holds
//! no path-dependent value; [`StoredRecordSet::decode`] rebuilds them for the
//! [`Binding`]'s file. The import and reference-evidence sections are in
//! [`evidence`](super::evidence).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Binding, DecodeError, EncodeError, LinkTable, Locator, record_locator};
use crate::shared::{
    Attribute, AttachedComment, CodeRange, CommentAttachment, CommentKind, Diagnostic, DiagnosticCategory,
    DiagnosticConfidence, DiagnosticKind, DiagnosticMetadata, DiagnosticSeverity, DiagnosticSource, DocParam,
    DocTag, DocsFacet, EnumData, EnumVariantData, FieldData, FunctionData, GenericParam, GenericParamKind,
    IdentityFacet, MetricsFacet, ModuleData, Modifier, ParameterData, ParameterSymbolData, ParsedDocs,
    ProvenanceFacet, ReceiverInfo, ReceiverKind, RelationFacet, ReturnData, SchemaVersion, SemanticFacet,
    SourceContext, SourceFacet, SymbolKindData, SymbolKindV2, SymbolRecord, SymbolRef, SymbolScope, TextPoint,
    TextSpan, TriState, TypeAliasData, TypeData, TypeFacet, TypeView, TypeViewKind, VariableData,
    VisibilityFacet, VisibilityLevel,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredPoint {
    line: u32,
    column: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredSpan {
    start: StoredPoint,
    end: StoredPoint,
    start_byte: u32,
    end_byte: u32,
}

impl From<&TextSpan> for StoredSpan {
    fn from(span: &TextSpan) -> Self {
        Self {
            start: StoredPoint { line: span.start.line, column: span.start.column },
            end: StoredPoint { line: span.end.line, column: span.end.column },
            start_byte: span.start_byte,
            end_byte: span.end_byte,
        }
    }
}

impl From<StoredSpan> for TextSpan {
    fn from(span: StoredSpan) -> Self {
        Self {
            start: TextPoint { line: span.start.line, column: span.start.column },
            end: TextPoint { line: span.end.line, column: span.end.column },
            start_byte: span.start_byte,
            end_byte: span.end_byte,
        }
    }
}

pub(crate) fn encode_span(span: Option<&TextSpan>) -> Option<StoredSpan> {
    span.map(StoredSpan::from)
}

pub(crate) fn decode_span(span: Option<StoredSpan>) -> Option<TextSpan> {
    span.map(TextSpan::from)
}

/// A [`SymbolRef`] whose `id` is the linked declaration's [`Locator`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredRef {
    id: Option<Locator>,
    name: String,
    qualified_name: Option<String>,
    source_span: Option<StoredSpan>,
}

impl StoredRef {
    pub(crate) fn encode(reference: &SymbolRef, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            id: reference.id.as_ref().map(|id| links.locate(id)).transpose()?,
            name: reference.name.clone(),
            qualified_name: reference.qualified_name.clone(),
            source_span: encode_span(reference.source_span.as_ref()),
        })
    }

    pub(crate) fn decode(self, binding: &mut Binding<'_>) -> SymbolRef {
        SymbolRef {
            id: self.id.map(|locator| binding.id(&locator)),
            name: self.name,
            qualified_name: self.qualified_name,
            source_span: decode_span(self.source_span),
        }
    }
}

pub(crate) fn encode_refs(references: &[SymbolRef], links: &LinkTable) -> Result<Vec<StoredRef>, EncodeError> {
    references.iter().map(|reference| StoredRef::encode(reference, links)).collect()
}

pub(crate) fn decode_refs(references: Vec<StoredRef>, binding: &mut Binding<'_>) -> Vec<SymbolRef> {
    references.into_iter().map(|reference| reference.decode(binding)).collect()
}

fn encode_opt_ref(reference: Option<&SymbolRef>, links: &LinkTable) -> Result<Option<StoredRef>, EncodeError> {
    reference.map(|reference| StoredRef::encode(reference, links)).transpose()
}

/// A `serde_json::Value` in a form postcard can encode. A `Map` keeps the
/// source map's iteration order and never repeats a key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) enum StoredValue {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    F64(f64),
    String(String),
    Array(Vec<StoredValue>),
    Map(Vec<(String, StoredValue)>),
}

impl StoredValue {
    pub(crate) fn encode(value: &serde_json::Value) -> Result<Self, EncodeError> {
        use serde_json::Value;
        Ok(match value {
            Value::Null => Self::Null,
            Value::Bool(value) => Self::Bool(*value),
            Value::Number(number) => {
                if let Some(value) = number.as_u64() {
                    Self::U64(value)
                } else if let Some(value) = number.as_i64() {
                    Self::I64(value)
                } else if let Some(value) = number.as_f64() {
                    Self::F64(value)
                } else {
                    return Err(EncodeError(format!("a number with no 64-bit form: {number}")));
                }
            }
            Value::String(value) => Self::String(value.clone()),
            Value::Array(values) => Self::Array(values.iter().map(Self::encode).collect::<Result<_, _>>()?),
            Value::Object(map) => Self::Map(encode_entries(map)?),
        })
    }

    pub(crate) fn decode(self) -> Result<serde_json::Value, DecodeError> {
        use serde_json::Value;
        Ok(match self {
            Self::Null => Value::Null,
            Self::Bool(value) => Value::Bool(value),
            Self::I64(value) => Value::from(value),
            Self::U64(value) => Value::from(value),
            Self::F64(value) => Value::Number(
                serde_json::Number::from_f64(value).ok_or_else(|| DecodeError::new("a non-finite stored number"))?,
            ),
            Self::String(value) => Value::String(value),
            Self::Array(values) => Value::Array(values.into_iter().map(Self::decode).collect::<Result<_, _>>()?),
            Self::Map(entries) => {
                let mut map = serde_json::Map::with_capacity(entries.len());
                for (key, value) in entries {
                    if map.insert(key, value.decode()?).is_some() {
                        return Err(DecodeError::new("a stored map repeats a key"));
                    }
                }
                Value::Object(map)
            }
        })
    }
}

fn encode_entries<'v>(
    entries: impl IntoIterator<Item = (&'v String, &'v serde_json::Value)>,
) -> Result<Vec<(String, StoredValue)>, EncodeError> {
    entries.into_iter().map(|(key, value)| Ok((key.clone(), StoredValue::encode(value)?))).collect()
}

fn encode_opt_value(value: Option<&serde_json::Value>) -> Result<Option<StoredValue>, EncodeError> {
    value.map(StoredValue::encode).transpose()
}

fn decode_opt_value(value: Option<StoredValue>) -> Result<Option<serde_json::Value>, DecodeError> {
    value.map(StoredValue::decode).transpose()
}

fn decode_extensions(
    entries: Vec<(String, StoredValue)>,
) -> Result<BTreeMap<String, serde_json::Value>, DecodeError> {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        if map.insert(key, value.decode()?).is_some() {
            return Err(DecodeError::new("a stored map repeats a key"));
        }
    }
    Ok(map)
}

/// A file's declaration records. The provenance every record shares is held
/// once; the language, schema version and path are the reader's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredRecordSet {
    extractor: String,
    extractor_version: String,
    records: Vec<StoredRecord>,
}

impl StoredRecordSet {
    /// Every record must share one language, schema version
    /// [`SchemaVersion::CURRENT`], `source.file_path`, extractor and
    /// extractor version, and every ID it links to must be in `links`. An
    /// empty set stores empty extractor strings.
    pub(crate) fn encode<'r>(
        records: impl IntoIterator<Item = &'r SymbolRecord>,
        links: &LinkTable,
    ) -> Result<Self, EncodeError> {
        let mut first: Option<&SymbolRecord> = None;
        let mut stored = Vec::new();
        for record in records {
            if record.schema_version != SchemaVersion::CURRENT {
                return Err(EncodeError(format!(
                    "a record of schema {}.{}",
                    record.schema_version.major, record.schema_version.minor
                )));
            }
            let first = *first.get_or_insert(record);
            if record.language != first.language
                || record.source.file_path != first.source.file_path
                || record.provenance.extractor != first.provenance.extractor
                || record.provenance.extractor_version != first.provenance.extractor_version
            {
                return Err(EncodeError(format!(
                    "records of more than one file or extractor in one set: {}",
                    record.identity.stable_key
                )));
            }
            stored.push(StoredRecord::encode(record, links)?);
        }
        Ok(Self {
            extractor: first.map(|record| record.provenance.extractor.clone()).unwrap_or_default(),
            extractor_version: first.map(|record| record.provenance.extractor_version.clone()).unwrap_or_default(),
            records: stored,
        })
    }

    pub(crate) fn decode(self, binding: &mut Binding<'_>) -> Result<Vec<SymbolRecord>, DecodeError> {
        let Self { extractor, extractor_version, records } = self;
        records.into_iter().map(|record| record.decode(&extractor, &extractor_version, binding)).collect()
    }
}

/// Per-record values the `Docs` and `Metrics` sections hold apart from the
/// records, so a lookup that needs neither never decodes them: one entry per
/// item or member record and one per local, each list in the order of its
/// records section, with a digest of the identities (kind, in-file
/// qualified name, ordinal) the entries belong to. A reader that also read
/// the records checks both, so an entry can never reach another record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredRecordFacet<T> {
    items: Vec<T>,
    items_identity: [u8; 32],
    locals: Vec<T>,
    locals_identity: [u8; 32],
}

/// The `Docs` section.
pub(crate) type StoredDocsSection = StoredRecordFacet<StoredRecordDocs>;

/// The `Metrics` section. An entry is `None` only in a damaged section: under
/// the metrics capability every record has the facet.
pub(crate) type StoredMetricsSection = StoredRecordFacet<Option<StoredMetrics>>;

/// One record's documentation: its `docs` facet and the doc comments of its
/// `kind_data`, by [`SymbolKindData::doc_slots`] position.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredRecordDocs {
    docs: StoredDocs,
    slots: Vec<Option<String>>,
}

impl StoredRecordDocs {
    pub(crate) fn encode(record: &SymbolRecord) -> Self {
        Self {
            docs: StoredDocs::from(&record.docs),
            slots: record.kind_data.doc_slots().into_iter().cloned().collect(),
        }
    }

    /// Puts the documentation back on `record`, which must have exactly as
    /// many doc slots.
    pub(crate) fn apply(self, record: &mut SymbolRecord) -> Result<(), &'static str> {
        let mut slots = record.kind_data.doc_slots_mut();
        if slots.len() != self.slots.len() {
            return Err("documentation that disagrees with its record's payload");
        }
        for (slot, docs) in slots.iter_mut().zip(self.slots) {
            **slot = docs;
        }
        record.docs = self.docs.into();
        Ok(())
    }
}

impl<T> StoredRecordFacet<T> {
    /// The entries `entry` makes of `items` and `locals`, the records of the
    /// `Items` and `Locals` sections in their stored order.
    pub(crate) fn encode<'r>(
        items: &[&'r SymbolRecord],
        locals: &[&'r SymbolRecord],
        entry: impl Fn(&SymbolRecord) -> T,
    ) -> Result<Self, EncodeError> {
        let digest = |records: &[&SymbolRecord]| {
            identity_digest(records.iter().copied()).ok_or_else(|| EncodeError("a record key without an ordinal".into()))
        };
        Ok(Self {
            items: items.iter().map(|record| entry(record)).collect(),
            items_identity: digest(items)?,
            locals: locals.iter().map(|record| entry(record)).collect(),
            locals_identity: digest(locals)?,
        })
    }

    /// Applies each entry to its record with `apply`: the item entries to
    /// `items`, and the local entries to `locals` when they were read. The
    /// local entries must number `local_count` (the items section's local
    /// slots) either way.
    pub(crate) fn apply(
        self,
        items: &mut [SymbolRecord],
        local_count: usize,
        locals: Option<&mut [SymbolRecord]>,
        mut apply: impl FnMut(&mut SymbolRecord, T) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        if self.items.len() != items.len() || self.locals.len() != local_count {
            return Err("a per-record section whose entries do not match its records");
        }
        if identity_digest(items.iter()) != Some(self.items_identity) {
            return Err("a per-record section written for other item records");
        }
        for (record, entry) in items.iter_mut().zip(self.items) {
            apply(record, entry)?;
        }
        if let Some(locals) = locals {
            if identity_digest(locals.iter()) != Some(self.locals_identity) {
                return Err("a per-record section written for other local records");
            }
            for (record, entry) in locals.iter_mut().zip(self.locals) {
                apply(record, entry)?;
            }
        }
        Ok(())
    }
}

/// The digest of `records`' path-free identities, in order; `None` when a
/// record's key carries no ordinal.
fn identity_digest<'r>(records: impl IntoIterator<Item = &'r SymbolRecord>) -> Option<[u8; 32]> {
    let identities: Option<Vec<(SymbolKindV2, &str, u32)>> = records
        .into_iter()
        .map(|record| {
            let ordinal = record.identity.stable_key.rsplit_once("::")?.1.parse::<u32>().ok()?;
            Some((record.kind, record.identity.qualified_name.as_str(), ordinal))
        })
        .collect();
    Some(identities_digest(identities?))
}

/// The digest [`StoredRecordFacet`] keeps of `(kind, in-file qualified name,
/// ordinal)` identities, in order.
pub(crate) fn identities_digest<'n>(identities: impl IntoIterator<Item = (SymbolKindV2, &'n str, u32)>) -> [u8; 32] {
    let mut bytes = Vec::new();
    for identity in identities {
        // Postcard prefixes each string with its length, so the
        // concatenation is unambiguous; unit enums and strings always encode.
        bytes.extend(postcard::to_allocvec(&identity).expect("an identity encodes"));
    }
    biscuit_hash::blake3_hash_bytes(&bytes)
}

impl StoredMetrics {
    pub(crate) fn encode(record: &SymbolRecord) -> Option<Self> {
        record.metrics.as_ref().map(Self::from)
    }
}

/// A [`SymbolRecord`] without its path-dependent values, its documentation
/// ([`StoredRecordDocs`]) and its metrics, which other sections hold.
/// `ordinal`, `kind` and `identity.qualified_name` are its [`Locator`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredRecord {
    ordinal: u32,
    kind: SymbolKindV2,
    scope: SymbolScope,
    identity: StoredIdentity,
    source: StoredSource,
    visibility: StoredVisibility,
    attributes: Vec<StoredAttribute>,
    modifiers: Vec<StoredModifier>,
    type_info: StoredTypeFacet,
    relations: StoredRelations,
    semantics: StoredSemantics,
    provenance: StoredProvenance,
    kind_data: StoredKindData,
    extensions: Vec<(String, StoredValue)>,
}

impl StoredRecord {
    fn encode(record: &SymbolRecord, links: &LinkTable) -> Result<Self, EncodeError> {
        let locator = record_locator(record)?;
        Ok(Self {
            ordinal: locator.ordinal,
            kind: record.kind,
            scope: record.scope,
            identity: StoredIdentity::from(&record.identity),
            source: StoredSource::from(&record.source),
            visibility: StoredVisibility::from(&record.visibility),
            attributes: record.attributes.iter().map(StoredAttribute::from).collect(),
            modifiers: record.modifiers.iter().map(StoredModifier::from).collect(),
            type_info: StoredTypeFacet::encode(&record.type_info, links)?,
            relations: StoredRelations::encode(&record.relations, links)?,
            semantics: StoredSemantics::from(&record.semantics),
            provenance: StoredProvenance { parse_pass: record.provenance.parse_pass.clone() },
            kind_data: StoredKindData::encode(&record.kind_data, links)?,
            extensions: encode_entries(&record.extensions)?,
        })
    }

    fn decode(
        self,
        extractor: &str,
        extractor_version: &str,
        binding: &mut Binding<'_>,
    ) -> Result<SymbolRecord, DecodeError> {
        if self.identity.qualified_name.is_empty() {
            return Err(DecodeError::new("a stored record with an empty qualified name"));
        }
        let locator =
            Locator { kind: self.kind, qualified_name: self.identity.qualified_name.clone(), ordinal: self.ordinal };
        Ok(SymbolRecord {
            schema_version: SchemaVersion::CURRENT,
            id: binding.id(&locator),
            language: binding.language(),
            kind: self.kind,
            scope: self.scope,
            identity: self.identity.decode(binding.stable_key(&locator)),
            source: self.source.decode(binding),
            visibility: self.visibility.into(),
            docs: DocsFacet::default(),
            attributes: self.attributes.into_iter().map(Attribute::from).collect(),
            modifiers: self.modifiers.into_iter().map(Modifier::from).collect(),
            type_info: self.type_info.decode(binding)?,
            relations: self.relations.decode(binding),
            semantics: self.semantics.into(),
            metrics: None,
            provenance: ProvenanceFacet {
                extractor: extractor.to_string(),
                extractor_version: extractor_version.to_string(),
                parse_pass: self.provenance.parse_pass,
            },
            kind_data: self.kind_data.decode(binding)?,
            extensions: decode_extensions(self.extensions)?,
        })
    }
}

/// An [`IdentityFacet`] without `stable_key`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredIdentity {
    name: String,
    display_name: String,
    qualified_name: String,
    is_namespace_rooted: bool,
    container_name: Option<String>,
    container_kind: Option<SymbolKindV2>,
    keyword: Option<String>,
}

impl From<&IdentityFacet> for StoredIdentity {
    fn from(identity: &IdentityFacet) -> Self {
        Self {
            name: identity.name.clone(),
            display_name: identity.display_name.clone(),
            qualified_name: identity.qualified_name.clone(),
            is_namespace_rooted: identity.is_namespace_rooted,
            container_name: identity.container_name.clone(),
            container_kind: identity.container_kind,
            keyword: identity.keyword.clone(),
        }
    }
}

impl StoredIdentity {
    fn decode(self, stable_key: String) -> IdentityFacet {
        IdentityFacet {
            name: self.name,
            display_name: self.display_name,
            qualified_name: self.qualified_name,
            is_namespace_rooted: self.is_namespace_rooted,
            container_name: self.container_name,
            container_kind: self.container_kind,
            keyword: self.keyword,
            stable_key,
        }
    }
}

/// A [`SourceFacet`] without `file_path`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredSource {
    declaration_span: StoredSpan,
    body_span: Option<StoredSpan>,
    name_span: Option<StoredSpan>,
    doc_span: Option<StoredSpan>,
    source_text: Option<String>,
    declaration_text: Option<String>,
    signature_text: Option<String>,
    body_text: Option<String>,
}

impl From<&SourceFacet> for StoredSource {
    fn from(source: &SourceFacet) -> Self {
        Self {
            declaration_span: StoredSpan::from(&source.declaration_span),
            body_span: encode_span(source.body_span.as_ref()),
            name_span: encode_span(source.name_span.as_ref()),
            doc_span: encode_span(source.doc_span.as_ref()),
            source_text: source.source_text.clone(),
            declaration_text: source.declaration_text.clone(),
            signature_text: source.signature_text.clone(),
            body_text: source.body_text.clone(),
        }
    }
}

impl StoredSource {
    fn decode(self, binding: &Binding<'_>) -> SourceFacet {
        SourceFacet {
            file_path: binding.path().to_path_buf(),
            declaration_span: self.declaration_span.into(),
            body_span: decode_span(self.body_span),
            name_span: decode_span(self.name_span),
            doc_span: decode_span(self.doc_span),
            source_text: self.source_text,
            declaration_text: self.declaration_text,
            signature_text: self.signature_text,
            body_text: self.body_text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredVisibility {
    level: VisibilityLevel,
    is_exported: bool,
    is_reexported: bool,
    is_default_export: bool,
    is_imported: bool,
    is_external: bool,
    is_generated: bool,
    is_synthetic: bool,
    is_deprecated: bool,
    is_experimental: bool,
    is_test: bool,
    is_runnable_test: bool,
}

impl From<&VisibilityFacet> for StoredVisibility {
    fn from(visibility: &VisibilityFacet) -> Self {
        Self {
            level: visibility.level,
            is_exported: visibility.is_exported,
            is_reexported: visibility.is_reexported,
            is_default_export: visibility.is_default_export,
            is_imported: visibility.is_imported,
            is_external: visibility.is_external,
            is_generated: visibility.is_generated,
            is_synthetic: visibility.is_synthetic,
            is_deprecated: visibility.is_deprecated,
            is_experimental: visibility.is_experimental,
            is_test: visibility.is_test,
            is_runnable_test: visibility.is_runnable_test,
        }
    }
}

impl From<StoredVisibility> for VisibilityFacet {
    fn from(visibility: StoredVisibility) -> Self {
        Self {
            level: visibility.level,
            is_exported: visibility.is_exported,
            is_reexported: visibility.is_reexported,
            is_default_export: visibility.is_default_export,
            is_imported: visibility.is_imported,
            is_external: visibility.is_external,
            is_generated: visibility.is_generated,
            is_synthetic: visibility.is_synthetic,
            is_deprecated: visibility.is_deprecated,
            is_experimental: visibility.is_experimental,
            is_test: visibility.is_test,
            is_runnable_test: visibility.is_runnable_test,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredDocs {
    raw_doc: Option<String>,
    comments: Vec<StoredComment>,
    parsed: Option<StoredParsedDocs>,
}

impl From<&DocsFacet> for StoredDocs {
    fn from(docs: &DocsFacet) -> Self {
        Self {
            raw_doc: docs.raw_doc.clone(),
            comments: docs.comments.iter().map(StoredComment::from).collect(),
            parsed: docs.parsed.as_ref().map(StoredParsedDocs::from),
        }
    }
}

impl From<StoredDocs> for DocsFacet {
    fn from(docs: StoredDocs) -> Self {
        Self {
            raw_doc: docs.raw_doc,
            comments: docs.comments.into_iter().map(AttachedComment::from).collect(),
            parsed: docs.parsed.map(ParsedDocs::from),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredComment {
    kind: CommentKind,
    attachment: CommentAttachment,
    span: StoredSpan,
    raw_text: String,
    cleaned_text: String,
    line_distance: Option<u16>,
}

impl From<&AttachedComment> for StoredComment {
    fn from(comment: &AttachedComment) -> Self {
        Self {
            kind: comment.kind,
            attachment: comment.attachment,
            span: StoredSpan::from(&comment.span),
            raw_text: comment.raw_text.clone(),
            cleaned_text: comment.cleaned_text.clone(),
            line_distance: comment.line_distance,
        }
    }
}

impl From<StoredComment> for AttachedComment {
    fn from(comment: StoredComment) -> Self {
        Self {
            kind: comment.kind,
            attachment: comment.attachment,
            span: comment.span.into(),
            raw_text: comment.raw_text,
            cleaned_text: comment.cleaned_text,
            line_distance: comment.line_distance,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredParsedDocs {
    summary: Option<String>,
    params: Vec<StoredDocParam>,
    returns: Option<String>,
    tags: Vec<StoredDocTag>,
}

impl From<&ParsedDocs> for StoredParsedDocs {
    fn from(docs: &ParsedDocs) -> Self {
        Self {
            summary: docs.summary.clone(),
            params: docs
                .params
                .iter()
                .map(|param| StoredDocParam { name: param.name.clone(), description: param.description.clone() })
                .collect(),
            returns: docs.returns.clone(),
            tags: docs.tags.iter().map(|tag| StoredDocTag { name: tag.name.clone(), value: tag.value.clone() }).collect(),
        }
    }
}

impl From<StoredParsedDocs> for ParsedDocs {
    fn from(docs: StoredParsedDocs) -> Self {
        Self {
            summary: docs.summary,
            params: docs
                .params
                .into_iter()
                .map(|param| DocParam { name: param.name, description: param.description })
                .collect(),
            returns: docs.returns,
            tags: docs.tags.into_iter().map(|tag| DocTag { name: tag.name, value: tag.value }).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredDocParam {
    name: String,
    description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredDocTag {
    name: String,
    value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredAttribute {
    name: String,
    value: Option<String>,
}

impl From<&Attribute> for StoredAttribute {
    fn from(attribute: &Attribute) -> Self {
        Self { name: attribute.name.clone(), value: attribute.value.clone() }
    }
}

impl From<StoredAttribute> for Attribute {
    fn from(attribute: StoredAttribute) -> Self {
        Self { name: attribute.name, value: attribute.value }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum StoredModifier {
    Static,
    StaticStorage,
    Async,
    Const,
    Readonly,
    Unsafe,
    Mut,
    Custom(String),
}

impl From<&Modifier> for StoredModifier {
    fn from(modifier: &Modifier) -> Self {
        match modifier {
            Modifier::Static => Self::Static,
            Modifier::StaticStorage => Self::StaticStorage,
            Modifier::Async => Self::Async,
            Modifier::Const => Self::Const,
            Modifier::Readonly => Self::Readonly,
            Modifier::Unsafe => Self::Unsafe,
            Modifier::Mut => Self::Mut,
            Modifier::Custom(value) => Self::Custom(value.clone()),
        }
    }
}

impl From<StoredModifier> for Modifier {
    fn from(modifier: StoredModifier) -> Self {
        match modifier {
            StoredModifier::Static => Self::Static,
            StoredModifier::StaticStorage => Self::StaticStorage,
            StoredModifier::Async => Self::Async,
            StoredModifier::Const => Self::Const,
            StoredModifier::Readonly => Self::Readonly,
            StoredModifier::Unsafe => Self::Unsafe,
            StoredModifier::Mut => Self::Mut,
            StoredModifier::Custom(value) => Self::Custom(value),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredTypeFacet {
    primary_type: Option<String>,
    views: Vec<StoredTypeView>,
    generic_params: Vec<StoredGenericParam>,
    constraints: Vec<String>,
    nullability: Option<String>,
}

impl StoredTypeFacet {
    fn encode(facet: &TypeFacet, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            primary_type: facet.primary_type.clone(),
            views: facet.views.iter().map(|view| StoredTypeView::encode(view, links)).collect::<Result<_, _>>()?,
            generic_params: facet.generic_params.iter().map(StoredGenericParam::from).collect(),
            constraints: facet.constraints.clone(),
            nullability: facet.nullability.clone(),
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> Result<TypeFacet, DecodeError> {
        Ok(TypeFacet {
            primary_type: self.primary_type,
            views: self.views.into_iter().map(|view| view.decode(binding)).collect::<Result<_, _>>()?,
            generic_params: self.generic_params.into_iter().map(GenericParam::from).collect(),
            constraints: self.constraints,
            nullability: self.nullability,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredTypeView {
    kind: TypeViewKind,
    text: Option<String>,
    ast: Option<StoredValue>,
    referenced_symbol_ids: Vec<Locator>,
}

impl StoredTypeView {
    fn encode(view: &TypeView, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            kind: view.kind,
            text: view.text.clone(),
            ast: encode_opt_value(view.ast.as_ref())?,
            referenced_symbol_ids: view.referenced_symbol_ids.iter().map(|id| links.locate(id)).collect::<Result<_, _>>()?,
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> Result<TypeView, DecodeError> {
        Ok(TypeView {
            kind: self.kind,
            text: self.text,
            ast: decode_opt_value(self.ast)?,
            referenced_symbol_ids: self.referenced_symbol_ids.iter().map(|locator| binding.id(locator)).collect(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredGenericParam {
    name: String,
    kind: GenericParamKind,
    constraints: Vec<String>,
    default: Option<String>,
    variance: Option<String>,
    position: u16,
}

impl From<&GenericParam> for StoredGenericParam {
    fn from(param: &GenericParam) -> Self {
        Self {
            name: param.name.clone(),
            kind: param.kind,
            constraints: param.constraints.clone(),
            default: param.default.clone(),
            variance: param.variance.clone(),
            position: param.position,
        }
    }
}

impl From<StoredGenericParam> for GenericParam {
    fn from(param: StoredGenericParam) -> Self {
        Self {
            name: param.name,
            kind: param.kind,
            constraints: param.constraints,
            default: param.default,
            variance: param.variance,
            position: param.position,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredRelations {
    parent: Option<StoredRef>,
    container: Option<StoredRef>,
    members: Vec<StoredRef>,
    extends: Vec<StoredRef>,
    implements: Vec<StoredRef>,
    unclassified_bases: Vec<StoredRef>,
    overrides: Vec<StoredRef>,
    references: Vec<StoredRef>,
    referenced_by: Vec<StoredRef>,
    dependencies: Vec<StoredRef>,
    related: Vec<StoredRef>,
}

impl StoredRelations {
    fn encode(relations: &RelationFacet, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            parent: encode_opt_ref(relations.parent.as_ref(), links)?,
            container: encode_opt_ref(relations.container.as_ref(), links)?,
            members: encode_refs(&relations.members, links)?,
            extends: encode_refs(&relations.extends, links)?,
            implements: encode_refs(&relations.implements, links)?,
            unclassified_bases: encode_refs(&relations.unclassified_bases, links)?,
            overrides: encode_refs(&relations.overrides, links)?,
            references: encode_refs(&relations.references, links)?,
            referenced_by: encode_refs(&relations.referenced_by, links)?,
            dependencies: encode_refs(&relations.dependencies, links)?,
            related: encode_refs(&relations.related, links)?,
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> RelationFacet {
        RelationFacet {
            parent: self.parent.map(|reference| reference.decode(binding)),
            container: self.container.map(|reference| reference.decode(binding)),
            members: decode_refs(self.members, binding),
            extends: decode_refs(self.extends, binding),
            implements: decode_refs(self.implements, binding),
            unclassified_bases: decode_refs(self.unclassified_bases, binding),
            overrides: decode_refs(self.overrides, binding),
            references: decode_refs(self.references, binding),
            referenced_by: decode_refs(self.referenced_by, binding),
            dependencies: decode_refs(self.dependencies, binding),
            related: decode_refs(self.related, binding),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredSemantics {
    is_pure: Option<TriState>,
    has_side_effects: Option<TriState>,
    may_throw: Option<TriState>,
    may_panic: Option<TriState>,
    is_recursive: Option<TriState>,
    mutates_self: Option<TriState>,
    mutates_arguments: Option<TriState>,
    reads_global_state: Option<TriState>,
    writes_global_state: Option<TriState>,
    allocates: Option<TriState>,
    blocks: Option<TriState>,
}

impl From<&SemanticFacet> for StoredSemantics {
    fn from(semantics: &SemanticFacet) -> Self {
        Self {
            is_pure: semantics.is_pure,
            has_side_effects: semantics.has_side_effects,
            may_throw: semantics.may_throw,
            may_panic: semantics.may_panic,
            is_recursive: semantics.is_recursive,
            mutates_self: semantics.mutates_self,
            mutates_arguments: semantics.mutates_arguments,
            reads_global_state: semantics.reads_global_state,
            writes_global_state: semantics.writes_global_state,
            allocates: semantics.allocates,
            blocks: semantics.blocks,
        }
    }
}

impl From<StoredSemantics> for SemanticFacet {
    fn from(semantics: StoredSemantics) -> Self {
        Self {
            is_pure: semantics.is_pure,
            has_side_effects: semantics.has_side_effects,
            may_throw: semantics.may_throw,
            may_panic: semantics.may_panic,
            is_recursive: semantics.is_recursive,
            mutates_self: semantics.mutates_self,
            mutates_arguments: semantics.mutates_arguments,
            reads_global_state: semantics.reads_global_state,
            writes_global_state: semantics.writes_global_state,
            allocates: semantics.allocates,
            blocks: semantics.blocks,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredMetrics {
    parameters: Option<u32>,
    has_docs: Option<bool>,
    lines: Option<u32>,
    cyclomatic: Option<u32>,
}

impl From<&MetricsFacet> for StoredMetrics {
    fn from(metrics: &MetricsFacet) -> Self {
        Self {
            parameters: metrics.parameters,
            has_docs: metrics.has_docs,
            lines: metrics.lines,
            cyclomatic: metrics.cyclomatic,
        }
    }
}

impl From<StoredMetrics> for MetricsFacet {
    fn from(metrics: StoredMetrics) -> Self {
        Self {
            parameters: metrics.parameters,
            has_docs: metrics.has_docs,
            lines: metrics.lines,
            cyclomatic: metrics.cyclomatic,
        }
    }
}

/// A [`ProvenanceFacet`] without the extractor fields the set holds once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredProvenance {
    parse_pass: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum StoredKindData {
    Function(StoredFunctionData),
    Type(StoredTypeData),
    TypeAlias(StoredTypeAliasData),
    Enum(StoredEnumData),
    Field(StoredFieldData),
    Module(StoredModuleData),
    Variable(StoredVariableData),
    Parameter(StoredParameterSymbolData),
    Unknown,
}

impl StoredKindData {
    fn encode(data: &SymbolKindData, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(match data {
            SymbolKindData::Function(data) => Self::Function(StoredFunctionData::encode(data, links)?),
            SymbolKindData::Type(data) => Self::Type(StoredTypeData::encode(data, links)?),
            SymbolKindData::TypeAlias(data) => Self::TypeAlias(StoredTypeAliasData {
                aliased_type_text: data.aliased_type_text.clone(),
                aliased_type_ast: encode_opt_value(data.aliased_type_ast.as_ref())?,
                is_recursive: data.is_recursive,
            }),
            SymbolKindData::Enum(data) => Self::Enum(StoredEnumData::from(data)),
            SymbolKindData::Field(data) => Self::Field(StoredFieldData::from(data)),
            SymbolKindData::Module(data) => {
                Self::Module(StoredModuleData { members: encode_refs(&data.members, links)? })
            }
            SymbolKindData::Variable(data) => Self::Variable(StoredVariableData {
                type_text: data.type_text.clone(),
                initializer_text: data.initializer_text.clone(),
                is_const: data.is_const,
            }),
            SymbolKindData::Parameter(data) => Self::Parameter(StoredParameterSymbolData {
                name: data.name.clone(),
                position: data.position,
                type_text: data.type_text.clone(),
            }),
            SymbolKindData::Unknown => Self::Unknown,
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> Result<SymbolKindData, DecodeError> {
        Ok(match self {
            Self::Function(data) => SymbolKindData::Function(data.decode(binding)?),
            Self::Type(data) => SymbolKindData::Type(data.decode(binding)),
            Self::TypeAlias(data) => SymbolKindData::TypeAlias(TypeAliasData {
                aliased_type_text: data.aliased_type_text,
                aliased_type_ast: decode_opt_value(data.aliased_type_ast)?,
                is_recursive: data.is_recursive,
            }),
            Self::Enum(data) => SymbolKindData::Enum(data.into()),
            Self::Field(data) => SymbolKindData::Field(data.into()),
            Self::Module(data) => SymbolKindData::Module(ModuleData { members: decode_refs(data.members, binding) }),
            Self::Variable(data) => SymbolKindData::Variable(VariableData {
                type_text: data.type_text,
                initializer_text: data.initializer_text,
                is_const: data.is_const,
            }),
            Self::Parameter(data) => SymbolKindData::Parameter(ParameterSymbolData {
                name: data.name,
                position: data.position,
                type_text: data.type_text,
            }),
            Self::Unknown => SymbolKindData::Unknown,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredFunctionData {
    receiver: Option<StoredReceiverInfo>,
    parameters: Vec<StoredParameterData>,
    return_info: StoredReturnData,
    abi: Option<String>,
    calling_convention: Option<String>,
    is_variadic: bool,
    arity: u16,
    overload_set: Vec<StoredRef>,
}

impl StoredFunctionData {
    fn encode(data: &FunctionData, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            receiver: data.receiver.as_ref().map(StoredReceiverInfo::from),
            parameters: data.parameters.iter().map(StoredParameterData::encode).collect::<Result<_, _>>()?,
            return_info: StoredReturnData::encode(&data.return_info)?,
            abi: data.abi.clone(),
            calling_convention: data.calling_convention.clone(),
            is_variadic: data.is_variadic,
            arity: data.arity,
            overload_set: encode_refs(&data.overload_set, links)?,
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> Result<FunctionData, DecodeError> {
        Ok(FunctionData {
            receiver: self.receiver.map(ReceiverInfo::from),
            parameters: self.parameters.into_iter().map(StoredParameterData::decode).collect::<Result<_, _>>()?,
            return_info: self.return_info.decode()?,
            abi: self.abi,
            calling_convention: self.calling_convention,
            is_variadic: self.is_variadic,
            arity: self.arity,
            overload_set: decode_refs(self.overload_set, binding),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredReceiverInfo {
    name: String,
    kind: StoredReceiverKind,
    type_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum StoredReceiverKind {
    Value,
    Ref,
    MutRef,
    This,
    Custom(String),
}

impl From<&ReceiverInfo> for StoredReceiverInfo {
    fn from(receiver: &ReceiverInfo) -> Self {
        Self {
            name: receiver.name.clone(),
            kind: match &receiver.kind {
                ReceiverKind::Value => StoredReceiverKind::Value,
                ReceiverKind::Ref => StoredReceiverKind::Ref,
                ReceiverKind::MutRef => StoredReceiverKind::MutRef,
                ReceiverKind::This => StoredReceiverKind::This,
                ReceiverKind::Custom(value) => StoredReceiverKind::Custom(value.clone()),
            },
            type_text: receiver.type_text.clone(),
        }
    }
}

impl From<StoredReceiverInfo> for ReceiverInfo {
    fn from(receiver: StoredReceiverInfo) -> Self {
        Self {
            name: receiver.name,
            kind: match receiver.kind {
                StoredReceiverKind::Value => ReceiverKind::Value,
                StoredReceiverKind::Ref => ReceiverKind::Ref,
                StoredReceiverKind::MutRef => ReceiverKind::MutRef,
                StoredReceiverKind::This => ReceiverKind::This,
                StoredReceiverKind::Custom(value) => ReceiverKind::Custom(value),
            },
            type_text: receiver.type_text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredParameterData {
    name: String,
    position: u16,
    label: Option<String>,
    type_text: Option<String>,
    type_ast: Option<StoredValue>,
    default_value: Option<String>,
    is_optional: bool,
    is_variadic: bool,
    is_keyword_only: bool,
    is_positional_only: bool,
    mutability: Option<String>,
    ownership_mode: Option<String>,
    attributes: Vec<StoredAttribute>,
}

impl StoredParameterData {
    fn encode(parameter: &ParameterData) -> Result<Self, EncodeError> {
        Ok(Self {
            name: parameter.name.clone(),
            position: parameter.position,
            label: parameter.label.clone(),
            type_text: parameter.type_text.clone(),
            type_ast: encode_opt_value(parameter.type_ast.as_ref())?,
            default_value: parameter.default_value.clone(),
            is_optional: parameter.is_optional,
            is_variadic: parameter.is_variadic,
            is_keyword_only: parameter.is_keyword_only,
            is_positional_only: parameter.is_positional_only,
            mutability: parameter.mutability.clone(),
            ownership_mode: parameter.ownership_mode.clone(),
            attributes: parameter.attributes.iter().map(StoredAttribute::from).collect(),
        })
    }

    fn decode(self) -> Result<ParameterData, DecodeError> {
        Ok(ParameterData {
            name: self.name,
            position: self.position,
            label: self.label,
            type_text: self.type_text,
            type_ast: decode_opt_value(self.type_ast)?,
            default_value: self.default_value,
            is_optional: self.is_optional,
            is_variadic: self.is_variadic,
            is_keyword_only: self.is_keyword_only,
            is_positional_only: self.is_positional_only,
            mutability: self.mutability,
            ownership_mode: self.ownership_mode,
            docs: None,
            attributes: self.attributes.into_iter().map(Attribute::from).collect(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredReturnData {
    type_text: Option<String>,
    type_ast: Option<StoredValue>,
    error_type: Option<String>,
    yields_type: Option<String>,
    never_returns: bool,
}

impl StoredReturnData {
    fn encode(data: &ReturnData) -> Result<Self, EncodeError> {
        Ok(Self {
            type_text: data.type_text.clone(),
            type_ast: encode_opt_value(data.type_ast.as_ref())?,
            error_type: data.error_type.clone(),
            yields_type: data.yields_type.clone(),
            never_returns: data.never_returns,
        })
    }

    fn decode(self) -> Result<ReturnData, DecodeError> {
        Ok(ReturnData {
            type_text: self.type_text,
            type_ast: decode_opt_value(self.type_ast)?,
            error_type: self.error_type,
            yields_type: self.yields_type,
            never_returns: self.never_returns,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredFieldData {
    name: String,
    qualified_name: Option<String>,
    type_text: Option<String>,
    visibility: Option<VisibilityLevel>,
    is_static: bool,
    is_readonly: bool,
    is_mutable: bool,
    is_optional: bool,
    default_value: Option<String>,
}

impl From<&FieldData> for StoredFieldData {
    fn from(field: &FieldData) -> Self {
        Self {
            name: field.name.clone(),
            qualified_name: field.qualified_name.clone(),
            type_text: field.type_text.clone(),
            visibility: field.visibility,
            is_static: field.is_static,
            is_readonly: field.is_readonly,
            is_mutable: field.is_mutable,
            is_optional: field.is_optional,
            default_value: field.default_value.clone(),
        }
    }
}

impl From<StoredFieldData> for FieldData {
    fn from(field: StoredFieldData) -> Self {
        Self {
            name: field.name,
            qualified_name: field.qualified_name,
            type_text: field.type_text,
            visibility: field.visibility,
            is_static: field.is_static,
            is_readonly: field.is_readonly,
            is_mutable: field.is_mutable,
            is_optional: field.is_optional,
            default_value: field.default_value,
            docs: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredTypeData {
    members: Vec<StoredRef>,
    fields: Vec<StoredFieldData>,
    constructors: Vec<StoredRef>,
    associated_types: Vec<String>,
    associated_constants: Vec<String>,
    is_abstract: bool,
    is_final: bool,
    is_sealed: bool,
    is_open: bool,
    is_partial: bool,
}

impl StoredTypeData {
    fn encode(data: &TypeData, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            members: encode_refs(&data.members, links)?,
            fields: data.fields.iter().map(StoredFieldData::from).collect(),
            constructors: encode_refs(&data.constructors, links)?,
            associated_types: data.associated_types.clone(),
            associated_constants: data.associated_constants.clone(),
            is_abstract: data.is_abstract,
            is_final: data.is_final,
            is_sealed: data.is_sealed,
            is_open: data.is_open,
            is_partial: data.is_partial,
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> TypeData {
        TypeData {
            members: decode_refs(self.members, binding),
            fields: self.fields.into_iter().map(FieldData::from).collect(),
            constructors: decode_refs(self.constructors, binding),
            associated_types: self.associated_types,
            associated_constants: self.associated_constants,
            is_abstract: self.is_abstract,
            is_final: self.is_final,
            is_sealed: self.is_sealed,
            is_open: self.is_open,
            is_partial: self.is_partial,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredEnumData {
    backing_type: Option<String>,
    variants: Vec<StoredEnumVariantData>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredEnumVariantData {
    name: String,
    discriminant: Option<String>,
    tuple_fields: Vec<String>,
    struct_fields: Vec<StoredFieldData>,
}

impl From<&EnumData> for StoredEnumData {
    fn from(data: &EnumData) -> Self {
        Self {
            backing_type: data.backing_type.clone(),
            variants: data
                .variants
                .iter()
                .map(|variant| StoredEnumVariantData {
                    name: variant.name.clone(),
                    discriminant: variant.discriminant.clone(),
                    tuple_fields: variant.tuple_fields.clone(),
                    struct_fields: variant.struct_fields.iter().map(StoredFieldData::from).collect(),
                })
                .collect(),
        }
    }
}

impl From<StoredEnumData> for EnumData {
    fn from(data: StoredEnumData) -> Self {
        Self {
            backing_type: data.backing_type,
            variants: data
                .variants
                .into_iter()
                .map(|variant| EnumVariantData {
                    name: variant.name,
                    discriminant: variant.discriminant,
                    tuple_fields: variant.tuple_fields,
                    struct_fields: variant.struct_fields.into_iter().map(FieldData::from).collect(),
                    docs: None,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredTypeAliasData {
    aliased_type_text: Option<String>,
    aliased_type_ast: Option<StoredValue>,
    is_recursive: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredModuleData {
    members: Vec<StoredRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredVariableData {
    type_text: Option<String>,
    initializer_text: Option<String>,
    is_const: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StoredParameterSymbolData {
    name: String,
    position: u16,
    type_text: Option<String>,
}

/// A file's diagnostics and the fingerprint of the inputs that produced them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredDiagnostics {
    fingerprint: String,
    diagnostics: Vec<StoredDiagnostic>,
}

impl StoredDiagnostics {
    pub(crate) fn encode(fingerprint: &str, diagnostics: &[Diagnostic]) -> Result<Self, EncodeError> {
        Ok(Self {
            fingerprint: fingerprint.to_string(),
            diagnostics: diagnostics.iter().map(StoredDiagnostic::from).collect(),
        })
    }

    pub(crate) fn decode(self) -> Result<(String, Vec<Diagnostic>), DecodeError> {
        Ok((self.fingerprint, self.diagnostics.into_iter().map(Diagnostic::from).collect()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredDiagnostic {
    kind: DiagnosticKind,
    message: String,
    range: StoredCodeRange,
    severity: DiagnosticSeverity,
    rule: Option<String>,
    context: Option<StoredSourceContext>,
    metadata: Option<StoredDiagnosticMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredCodeRange {
    start_line: usize,
    start_column: usize,
    end_line: usize,
    end_column: usize,
    start_byte: usize,
    end_byte: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredSourceContext {
    line_text: String,
    underline_column: usize,
    underline_length: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredDiagnosticMetadata {
    category: DiagnosticCategory,
    confidence: DiagnosticConfidence,
    source: DiagnosticSource,
    default_severity: DiagnosticSeverity,
    effective_severity: DiagnosticSeverity,
    is_enabled_by_default: bool,
    requires_experimental_semantics: bool,
}

impl From<&Diagnostic> for StoredDiagnostic {
    fn from(diagnostic: &Diagnostic) -> Self {
        let range = &diagnostic.range;
        Self {
            kind: diagnostic.kind,
            message: diagnostic.message.clone(),
            range: StoredCodeRange {
                start_line: range.start_line,
                start_column: range.start_column,
                end_line: range.end_line,
                end_column: range.end_column,
                start_byte: range.start_byte,
                end_byte: range.end_byte,
            },
            severity: diagnostic.severity,
            rule: diagnostic.rule.clone(),
            context: diagnostic.context.as_ref().map(|context| StoredSourceContext {
                line_text: context.line_text.clone(),
                underline_column: context.underline_column,
                underline_length: context.underline_length,
            }),
            metadata: diagnostic.metadata.as_ref().map(|metadata| StoredDiagnosticMetadata {
                category: metadata.category,
                confidence: metadata.confidence,
                source: metadata.source,
                default_severity: metadata.default_severity,
                effective_severity: metadata.effective_severity,
                is_enabled_by_default: metadata.is_enabled_by_default,
                requires_experimental_semantics: metadata.requires_experimental_semantics,
            }),
        }
    }
}

impl From<StoredDiagnostic> for Diagnostic {
    fn from(diagnostic: StoredDiagnostic) -> Self {
        let range = diagnostic.range;
        Self {
            kind: diagnostic.kind,
            message: diagnostic.message,
            range: CodeRange {
                start_line: range.start_line,
                start_column: range.start_column,
                end_line: range.end_line,
                end_column: range.end_column,
                start_byte: range.start_byte,
                end_byte: range.end_byte,
            },
            severity: diagnostic.severity,
            rule: diagnostic.rule,
            context: diagnostic.context.map(|context| SourceContext {
                line_text: context.line_text,
                underline_column: context.underline_column,
                underline_length: context.underline_length,
            }),
            metadata: diagnostic.metadata.map(|metadata| DiagnosticMetadata {
                category: metadata.category,
                confidence: metadata.confidence,
                source: metadata.source,
                default_severity: metadata.default_severity,
                effective_severity: metadata.effective_severity,
                is_enabled_by_default: metadata.is_enabled_by_default,
                requires_experimental_semantics: metadata.requires_experimental_semantics,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::super::evidence::{StoredImports, StoredReferenceEvidence};
    use super::super::{decode, encode};
    use super::*;
    use crate::file::query::{Capability, SymbolQuery};
    use crate::file::source_file::SourceFile;
    use crate::shared::{
        Confidence, CoverageState, FileSymbolIndex, LimitReason, OccurrenceKind, ReexportCaveat,
        ReexportCoverageState, ReexportEvidence, ReexportForm, ReexportLimitReason, SymbolId,
    };

    fn analyze(dir: &Path, name: &str, source: &str) -> FileSymbolIndex {
        let path = dir.join(name);
        std::fs::write(&path, source).expect("write fixture");
        let (result, _) = SourceFile::read(&path)
            .expect("read fixture")
            .analyze_retaining(&SymbolQuery::complete_index())
            .expect("analyze fixture");
        result.index
    }

    /// Every section of `index`, each through the frame encoding; the
    /// documentation and metrics of every record as item entries.
    fn store(index: &FileSymbolIndex) -> [super::super::Frame; 6] {
        let links = LinkTable::new(&index.symbols, []).expect("links");
        let records: Vec<&SymbolRecord> = index.symbols.iter().collect();
        [
            encode(&StoredRecordSet::encode(&index.symbols, &links).expect("records")).expect("frame"),
            encode(
                &StoredImports::encode(&index.imports, &index.exports, index.reexports.as_ref(), &links)
                    .expect("imports"),
            )
            .expect("frame"),
            encode(
                &StoredReferenceEvidence::encode(&index.occurrences, &index.reference_coverage, &links)
                    .expect("evidence"),
            )
            .expect("frame"),
            encode(&StoredDiagnostics::encode("fingerprint", &index.diagnostics).expect("diagnostics"))
                .expect("frame"),
            encode(&StoredDocsSection::encode(&records, &[], StoredRecordDocs::encode).expect("docs")).expect("frame"),
            encode(&StoredMetricsSection::encode(&records, &[], StoredMetrics::encode).expect("metrics"))
                .expect("frame"),
        ]
    }

    /// The decoded sections as the public JSON of the values they rebuild,
    /// with the stored occurrence starts.
    fn load(frames: &[super::super::Frame; 6], binding: &mut Binding<'_>) -> (serde_json::Value, Vec<Option<u32>>, Vec<Option<u32>>) {
        let mut records = decode::<StoredRecordSet>(&frames[0]).expect("records frame").decode(binding).expect("records");
        decode::<StoredDocsSection>(&frames[4])
            .expect("docs frame")
            .apply(&mut records, 0, None, |record, entry| entry.apply(record))
            .expect("docs");
        decode::<StoredMetricsSection>(&frames[5])
            .expect("metrics frame")
            .apply(&mut records, 0, None, |record, entry| {
                record.metrics = entry.map(MetricsFacet::from);
                Ok(())
            })
            .expect("metrics");
        let imports = decode::<StoredImports>(&frames[1]).expect("imports frame").decode(binding).expect("imports");
        let evidence =
            decode::<StoredReferenceEvidence>(&frames[2]).expect("evidence frame").decode(binding).expect("evidence");
        let (fingerprint, diagnostics) =
            decode::<StoredDiagnostics>(&frames[3]).expect("diagnostics frame").decode().expect("diagnostics");
        assert_eq!(fingerprint, "fingerprint");
        let value = json!({
            "symbols": records, "imports": imports.imports, "exports": imports.exports,
            "reexports": imports.reexports, "occurrences": evidence.occurrences,
            "reference_coverage": evidence.reference_coverage, "diagnostics": diagnostics,
            "import_inventory": imports.import_inventory,
        });
        (value, evidence.path_starts, evidence.import_starts)
    }

    fn public(index: &FileSymbolIndex) -> serde_json::Value {
        json!({
            "symbols": index.symbols, "imports": index.imports, "exports": index.exports,
            "reexports": index.reexports, "occurrences": index.occurrences,
            "reference_coverage": index.reference_coverage, "diagnostics": index.diagnostics,
            "import_inventory": crate::cache::stored_evidence::import_inventory(&index.imports),
        })
    }

    fn assert_round_trip(name: &str, source: &str) {
        let dir = tempfile::tempdir().expect("tempdir");
        let index = analyze(dir.path(), name, source);
        assert!(!index.symbols.is_empty(), "{name} has declarations");
        assert!(!index.reference_coverage.is_empty() && index.reexports.is_some(), "{name} has every section");

        let frames = store(&index);
        let (decoded, path_starts, import_starts) = load(&frames, &mut Binding::new(index.language, &index.file));

        assert_eq!(decoded, public(&index), "{name}");
        // A written path is the source text ending at the name; the import
        // start repeats the selected import span's.
        let expected_paths: Vec<Option<u32>> = index
            .occurrences
            .iter()
            .map(|occurrence| {
                let path = occurrence.target.qualified_name.as_ref()?;
                Some(occurrence.span.end_byte - u32::try_from(path.len()).expect("a short path"))
            })
            .collect();
        let expected_imports: Vec<Option<u32>> =
            index.occurrences.iter().map(|occurrence| occurrence.import_span.as_ref().map(|span| span.start_byte)).collect();
        assert_eq!(path_starts, expected_paths, "{name}");
        assert_eq!(import_starts, expected_imports, "{name}");
    }

    macro_rules! round_trip_tests {
        ($(#[test] fn $test:ident() { $name:literal => $source:expr })+) => {$(
            #[test]
            fn $test() {
                assert_round_trip($name, $source);
            }
        )+};
    }

    round_trip_tests! {
        #[test] fn rust_round_trips() { "sample.rs" => include_str!("../../../tests/fixtures/sample.rs") }
        #[test] fn typescript_round_trips() { "sample.ts" => include_str!("../../../tests/fixtures/sample.ts") }
        #[test] fn javascript_round_trips() { "sample.js" => include_str!("../../../tests/fixtures/sample.js") }
        #[test] fn python_round_trips() { "sample.py" => include_str!("../../../tests/fixtures/sample.py") }
        #[test] fn go_round_trips() { "sample.go" => include_str!("../../../tests/fixtures/sample.go") }
        #[test] fn java_round_trips() { "Sample.java" => include_str!("../../../tests/fixtures/Sample.java") }
        #[test] fn csharp_round_trips() { "sample.cs" => include_str!("../../../tests/fixtures/sample.cs") }
        #[test] fn c_round_trips() { "sample.c" => include_str!("../../../tests/fixtures/sample.c") }
        #[test] fn cpp_round_trips() { "sample.cpp" => include_str!("../../../tests/fixtures/sample.cpp") }
        #[test] fn swift_round_trips() { "sample.swift" => include_str!("../../../tests/fixtures/sample.swift") }
        #[test] fn scala_round_trips() { "sample.scala" => include_str!("../../../tests/fixtures/sample.scala") }
        #[test] fn php_round_trips() { "sample.php" => include_str!("../../../tests/fixtures/sample.php") }
        #[test] fn perl_round_trips() { "sample.pl" => include_str!("../../../tests/fixtures/sample.pl") }
        #[test] fn bash_round_trips() { "sample.sh" => include_str!("../../../tests/fixtures/sample.sh") }
        #[test] fn zsh_round_trips() { "sample.zsh" => include_str!("../../../tests/fixtures/sample.zsh") }
        #[test] fn lua_round_trips() { "sample.lua" => include_str!("../../../tests/fixtures/sample.lua") }
    }

    #[test]
    fn sections_stored_at_one_path_decode_as_another_paths_analysis() {
        let source = include_str!("../../../tests/fixtures/sample.rs");
        let (first, second) = (tempfile::tempdir().expect("tempdir"), tempfile::tempdir().expect("tempdir"));
        let at_first = analyze(first.path(), "sample.rs", source);
        let at_second = analyze(second.path(), "sample.rs", source);
        assert_ne!(public(&at_first), public(&at_second), "the analyses differ by path");
        assert!(at_first.symbols.iter().any(|record| record.relations.container.as_ref().is_some_and(|c| c.id.is_some())));

        let frames = store(&at_first);
        let (decoded, _, _) = load(&frames, &mut Binding::new(at_second.language, &at_second.file));

        assert_eq!(decoded, public(&at_second));
    }

    #[test]
    fn a_link_outside_the_table_or_records_of_two_files_are_not_stored() {
        let source = include_str!("../../../tests/fixtures/sample.rs");
        let (first, second) = (tempfile::tempdir().expect("tempdir"), tempfile::tempdir().expect("tempdir"));
        let at_first = analyze(first.path(), "sample.rs", source);
        let at_second = analyze(second.path(), "sample.rs", source);

        let mut record = at_first.symbols[0].clone();
        record.relations.related.push(SymbolRef {
            id: Some(SymbolId("no-such-declaration".into())),
            name: "ghost".into(),
            qualified_name: None,
            source_span: None,
        });
        let links = LinkTable::new(&at_first.symbols, []).expect("links");
        let error = StoredRecordSet::encode([&record], &links).unwrap_err();
        assert!(error.0.contains("no declaration of the file"), "{error}");

        let both: Vec<SymbolRecord> = at_first.symbols.iter().chain(&at_second.symbols).cloned().collect();
        let links = LinkTable::new(&both, []).expect("links");
        let error = StoredRecordSet::encode(&both, &links).unwrap_err();
        assert!(error.0.contains("more than one file"), "{error}");

        let empty = StoredRecordSet::encode([], &LinkTable::default()).expect("empty set");
        assert_eq!((empty.records.len(), empty.extractor.as_str()), (0, ""));
    }

    #[test]
    fn a_record_with_an_empty_qualified_name_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        let index = analyze(dir.path(), "sample.rs", include_str!("../../../tests/fixtures/sample.rs"));
        let links = LinkTable::new(&index.symbols, []).expect("links");
        let mut stored = StoredRecordSet::encode(&index.symbols, &links).expect("records");
        stored.records[0].identity.qualified_name.clear();

        let error = stored.decode(&mut Binding::new(index.language, &index.file)).unwrap_err();
        assert_eq!(error.0, "a stored record with an empty qualified name");
    }

    #[test]
    fn extensions_round_trip_and_a_repeated_key_or_non_finite_number_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        let index = analyze(dir.path(), "sample.rs", include_str!("../../../tests/fixtures/sample.rs"));
        let mut symbols = index.symbols.clone();
        let record = &mut symbols[0];
        let nested = json!({
            "b": [1, -2, 1.5, u64::MAX, i64::MIN, "text", null, true, { "inner": [] }],
            "a": {},
        });
        record.extensions.insert("x".into(), nested.clone());
        record.extensions.insert("y".into(), json!(false));
        let links = LinkTable::new(&symbols, []).expect("links");
        let record = &symbols[0];
        let frame = encode(&StoredRecordSet::encode([record], &links).expect("records")).expect("frame");

        let decoded = decode::<StoredRecordSet>(&frame)
            .expect("frame")
            .decode(&mut Binding::new(index.language, &index.file))
            .expect("records");
        // The documentation and metrics are other sections'.
        let mut expected = record.clone();
        expected.clear_documentation();
        expected.metrics = None;
        assert_eq!(serde_json::to_value(&decoded[0]).unwrap(), serde_json::to_value(&expected).unwrap());
        assert_eq!(StoredValue::encode(&json!(-2)).unwrap(), StoredValue::I64(-2));
        assert_eq!(StoredValue::encode(&json!(2)).unwrap(), StoredValue::U64(2));

        let repeated = StoredValue::Map(vec![("k".into(), StoredValue::Null), ("k".into(), StoredValue::Bool(true))]);
        assert_eq!(repeated.decode().unwrap_err().0, "a stored map repeats a key");
        let repeated_extension = vec![("k".into(), StoredValue::Null), ("k".into(), StoredValue::Null)];
        assert_eq!(decode_extensions(repeated_extension).unwrap_err().0, "a stored map repeats a key");
        assert_eq!(StoredValue::F64(f64::NAN).decode().unwrap_err().0, "a non-finite stored number");
        assert_eq!(StoredValue::F64(f64::INFINITY).decode().unwrap_err().0, "a non-finite stored number");
    }

    /// Asserts each listed variant's postcard byte is its position, and
    /// fails to compile when the enum gains a variant the list omits.
    macro_rules! pin {
        ($type:ident: $($variant:ident),+ $(,)?) => {{
            let _exhaustive = |value: $type| match value { $($type::$variant)|+ => () };
            for (index, value) in [$($type::$variant),+].iter().enumerate() {
                assert_eq!(
                    postcard::to_allocvec(value).expect("postcard"),
                    vec![u8::try_from(index).expect("one-byte index")],
                    "{}::{:?}",
                    stringify!($type),
                    value,
                );
            }
        }};
    }

    /// The public unit enums stored as they are: reordering one changes the
    /// meaning of every stored value, so the order is pinned here and a
    /// change must bump `SECTION_WIRE_VERSION`.
    #[test]
    fn reused_public_enums_keep_their_wire_bytes() {
        pin!(SymbolKindV2: Function, Method, Constructor, Type, Class, Interface, Enum, Trait, Module, Namespace,
            Field, Property, Variable, Constant, Parameter, TypeAlias, EnumVariant, Macro, Unknown);
        pin!(SymbolScope: Item, Member, Local);
        pin!(VisibilityLevel: Public, Protected, Private, Internal, Package, Crate, ModulePrivate, ProtectedInternal,
            PrivateProtected, Unknown);
        pin!(CommentKind: Doc, Line, Block);
        pin!(CommentAttachment: Leading, Trailing, Inline, Detached);
        pin!(TypeViewKind: Declared, Canonical, Resolved, Expanded);
        pin!(GenericParamKind: Type, Lifetime, Const);
        pin!(TriState: Yes, No, Unknown);
        pin!(OccurrenceKind: Call, Usage);
        pin!(Confidence: Scoped, NameOnly, Unresolved);
        pin!(CoverageState: Complete, Limited);
        pin!(LimitReason: UnsupportedLanguage, UnsupportedBindingForm, MissingCallCapture, IndirectDispatch,
            UnexpandedMacro, OwnershipUnknown, ParseError, EmptyReferenceQuery);
        pin!(ReexportCoverageState: Complete, Limited, NotApplicable);
        pin!(ReexportLimitReason: ParseError, GrammarGap, ComputedExportList, CrossFileExportList, ReboundBinding,
            ShadowedGlobal, DynamicForwarding, UnexpandedMacro);
        pin!(ReexportForm: Named, Wildcard, Namespace, Module, ValueCopy);
        pin!(ReexportEvidence: Syntax, Declared, Exposed);
        pin!(ReexportCaveat: MutableBinding, SourceUnresolved, FallbackLookup, UnstableFeature, InferredPackageName,
            GivensOnly);
        pin!(DiagnosticKind: Lint, Semantic, Syntax);
        pin!(DiagnosticSeverity: Info, Warning, Error);
        pin!(DiagnosticCategory: Correctness, Suspicious, Style, Performance, Pedantic, Restriction, Experimental);
        pin!(DiagnosticConfidence: High, Medium, Low, Experimental);
        pin!(DiagnosticSource: TreeSitterQuery, SemanticAnalysis, SyntaxParser, ExternalTool);
        // Stored in every analysis row's coverage; new capabilities are
        // appended.
        pin!(Capability: Declarations, Containment, References, Occurrences, Semantics, StructuredDocs, Diagnostics,
            Flags, Metrics, Reexports, Comparison, Documentation, Imports, InputReads);
        // The input reads section's; a change bumps `INPUT_READS_REVISION`.
        use crate::package::references::input_reads::{ReadAnchor, ReadKind};
        pin!(ReadAnchor: DeclaringFile, ManifestRoot, RepositoryRoot, Listed);
        pin!(ReadKind: Embed, Read);
    }
}
