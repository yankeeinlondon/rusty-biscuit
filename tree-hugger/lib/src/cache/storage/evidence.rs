//! The stored forms of a file's import, export and re-export facts and of its
//! per-occurrence reference evidence. Like [`records`](super::records) they
//! are positional and path-free: each linked ID is a [`Locator`] the reader
//! rebinds for its file.

use serde::{Deserialize, Serialize};

use super::records::{StoredRef, StoredSpan, decode_refs, decode_span, encode_refs, encode_span};
use super::{Binding, DecodeError, EncodeError, LinkTable};
use crate::cache::stored_evidence::import_inventory;
use crate::shared::{
    Confidence, CoverageState, ExportRecord, FieldAccess, FieldUse, ImportRecord, LimitReason, Occurrence, OccurrenceKind,
    ReexportCaveat, ReexportCoverage, ReexportCoverageState, ReexportEntry, ReexportEvidence, ReexportForm,
    ReexportLimit, ReexportLimitReason, ReexportReport, ReferenceCoverage, TextSpan,
};

/// A file's imports, exports and re-export report, with the import inventory
/// digest of [`import_inventory`] taken when they were stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredImports {
    imports: Vec<StoredImport>,
    exports: Vec<StoredExport>,
    reexports: Option<StoredReexportReport>,
    import_inventory: String,
}

#[derive(Debug, Clone)]
pub(crate) struct DecodedImports {
    pub(crate) imports: Vec<ImportRecord>,
    pub(crate) exports: Vec<ExportRecord>,
    pub(crate) reexports: Option<ReexportReport>,
    pub(crate) import_inventory: String,
}

impl StoredImports {
    pub(crate) fn encode(
        imports: &[ImportRecord],
        exports: &[ExportRecord],
        reexports: Option<&ReexportReport>,
        links: &LinkTable,
    ) -> Result<Self, EncodeError> {
        Ok(Self {
            imports: imports.iter().map(|import| StoredImport::encode(import, links)).collect::<Result<_, _>>()?,
            exports: exports.iter().map(|export| StoredExport::encode(export, links)).collect::<Result<_, _>>()?,
            reexports: reexports.map(StoredReexportReport::from),
            import_inventory: import_inventory(imports),
        })
    }

    pub(crate) fn decode(self, binding: &mut Binding<'_>) -> Result<DecodedImports, DecodeError> {
        Ok(DecodedImports {
            imports: self.imports.into_iter().map(|import| import.decode(binding)).collect(),
            exports: self.exports.into_iter().map(|export| export.decode(binding)).collect(),
            reexports: self.reexports.map(ReexportReport::from),
            import_inventory: self.import_inventory,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredImport {
    name: String,
    alias: Option<String>,
    source: Option<String>,
    span: StoredSpan,
    statement_span: Option<StoredSpan>,
    symbol: StoredRef,
    reexported: bool,
}

impl StoredImport {
    fn encode(import: &ImportRecord, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            name: import.name.clone(),
            alias: import.alias.clone(),
            source: import.source.clone(),
            span: StoredSpan::from(&import.span),
            statement_span: encode_span(import.statement_span.as_ref()),
            symbol: StoredRef::encode(&import.symbol, links)?,
            reexported: import.reexported,
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> ImportRecord {
        ImportRecord {
            name: self.name,
            alias: self.alias,
            source: self.source,
            span: self.span.into(),
            statement_span: decode_span(self.statement_span),
            symbol: self.symbol.decode(binding),
            reexported: self.reexported,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredExport {
    name: String,
    span: StoredSpan,
    symbol: StoredRef,
}

impl StoredExport {
    fn encode(export: &ExportRecord, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            name: export.name.clone(),
            span: StoredSpan::from(&export.span),
            symbol: StoredRef::encode(&export.symbol, links)?,
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> ExportRecord {
        ExportRecord { name: self.name, span: self.span.into(), symbol: self.symbol.decode(binding) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredReexportReport {
    coverage: StoredReexportCoverage,
    entries: Vec<StoredReexportEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredReexportCoverage {
    state: ReexportCoverageState,
    limits: Vec<StoredReexportLimit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredReexportLimit {
    reason: ReexportLimitReason,
    span: StoredSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredReexportEntry {
    form: ReexportForm,
    evidence: ReexportEvidence,
    exported_name: Option<String>,
    original_name: Option<String>,
    local_name: Option<String>,
    source: Option<String>,
    excluded_names: Vec<String>,
    scope: Option<String>,
    restriction: Option<String>,
    type_only: bool,
    conditional: bool,
    caveats: Vec<ReexportCaveat>,
    import_span: Option<StoredSpan>,
    span: StoredSpan,
    statement_span: StoredSpan,
}

impl From<&ReexportReport> for StoredReexportReport {
    fn from(report: &ReexportReport) -> Self {
        Self {
            coverage: StoredReexportCoverage {
                state: report.coverage.state,
                limits: report
                    .coverage
                    .limits
                    .iter()
                    .map(|limit| StoredReexportLimit { reason: limit.reason, span: StoredSpan::from(&limit.span) })
                    .collect(),
            },
            entries: report
                .entries
                .iter()
                .map(|entry| StoredReexportEntry {
                    form: entry.form,
                    evidence: entry.evidence,
                    exported_name: entry.exported_name.clone(),
                    original_name: entry.original_name.clone(),
                    local_name: entry.local_name.clone(),
                    source: entry.source.clone(),
                    excluded_names: entry.excluded_names.clone(),
                    scope: entry.scope.clone(),
                    restriction: entry.restriction.clone(),
                    type_only: entry.type_only,
                    conditional: entry.conditional,
                    caveats: entry.caveats.clone(),
                    import_span: encode_span(entry.import_span.as_ref()),
                    span: StoredSpan::from(&entry.span),
                    statement_span: StoredSpan::from(&entry.statement_span),
                })
                .collect(),
        }
    }
}

impl From<StoredReexportReport> for ReexportReport {
    fn from(report: StoredReexportReport) -> Self {
        Self {
            coverage: ReexportCoverage {
                state: report.coverage.state,
                limits: report
                    .coverage
                    .limits
                    .into_iter()
                    .map(|limit| ReexportLimit { reason: limit.reason, span: limit.span.into() })
                    .collect(),
            },
            entries: report
                .entries
                .into_iter()
                .map(|entry| ReexportEntry {
                    form: entry.form,
                    evidence: entry.evidence,
                    exported_name: entry.exported_name,
                    original_name: entry.original_name,
                    local_name: entry.local_name,
                    source: entry.source,
                    excluded_names: entry.excluded_names,
                    scope: entry.scope,
                    restriction: entry.restriction,
                    type_only: entry.type_only,
                    conditional: entry.conditional,
                    caveats: entry.caveats,
                    import_span: decode_span(entry.import_span),
                    span: entry.span.into(),
                    statement_span: entry.statement_span.into(),
                })
                .collect(),
        }
    }
}

/// A file's occurrences and the coverage of each owning region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredReferenceEvidence {
    occurrences: Vec<StoredOccurrence>,
    reference_coverage: Vec<StoredCoverage>,
}

/// `path_starts` and `import_starts` align with `occurrences`: each
/// occurrence's stored `path_start_byte` and `import_start_byte`, which the
/// cache's evidence checks compare with the source.
#[derive(Debug, Clone)]
pub(crate) struct DecodedEvidence {
    pub(crate) occurrences: Vec<Occurrence>,
    pub(crate) path_starts: Vec<Option<u32>>,
    pub(crate) import_starts: Vec<Option<u32>>,
    pub(crate) reference_coverage: Vec<ReferenceCoverage>,
}

impl StoredReferenceEvidence {
    pub(crate) fn encode(
        occurrences: &[Occurrence],
        coverage: &[ReferenceCoverage],
        links: &LinkTable,
    ) -> Result<Self, EncodeError> {
        Ok(Self {
            occurrences: occurrences
                .iter()
                .map(|occurrence| StoredOccurrence::encode(occurrence, links))
                .collect::<Result<_, _>>()?,
            reference_coverage: coverage
                .iter()
                .map(|coverage| StoredCoverage::encode(coverage, links))
                .collect::<Result<_, _>>()?,
        })
    }

    pub(crate) fn decode(self, binding: &mut Binding<'_>) -> Result<DecodedEvidence, DecodeError> {
        let path_starts = self.occurrences.iter().map(|occurrence| occurrence.path_start_byte).collect();
        let import_starts = self.occurrences.iter().map(|occurrence| occurrence.import_start_byte).collect();
        Ok(DecodedEvidence {
            occurrences: self.occurrences.into_iter().map(|occurrence| occurrence.decode(binding)).collect(),
            path_starts,
            import_starts,
            reference_coverage: self.reference_coverage.into_iter().map(|coverage| coverage.decode(binding)).collect(),
        })
    }
}

/// An [`Occurrence`] with the cache-only `path_start_byte` and
/// `import_start_byte` of `crate::cache::stored_evidence`, with the same
/// meaning: where `target.qualified_name` starts (`None` iff it is `None`),
/// and `import_span`'s start (`None` iff it is `None`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredOccurrence {
    owner: Option<StoredRef>,
    owner_span: StoredSpan,
    target: StoredRef,
    path_start_byte: Option<u32>,
    import_span: Option<StoredSpan>,
    import_start_byte: Option<u32>,
    candidates: Vec<StoredRef>,
    span: StoredSpan,
    kind: OccurrenceKind,
    confidence: Confidence,
    field_use: Option<StoredFieldUse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredFieldUse {
    access: FieldAccess,
    receiver: String,
    receiver_span: StoredSpan,
}

impl StoredOccurrence {
    fn encode(occurrence: &Occurrence, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            owner: occurrence.owner.as_ref().map(|owner| StoredRef::encode(owner, links)).transpose()?,
            owner_span: StoredSpan::from(&occurrence.owner_span),
            target: StoredRef::encode(&occurrence.target, links)?,
            path_start_byte: occurrence.target.qualified_name.as_ref().map(|path| path_start(&occurrence.span, path)),
            import_span: encode_span(occurrence.import_span.as_ref()),
            import_start_byte: occurrence.import_span.as_ref().map(|span| span.start_byte),
            candidates: encode_refs(&occurrence.candidates, links)?,
            span: StoredSpan::from(&occurrence.span),
            kind: occurrence.kind,
            confidence: occurrence.confidence,
            field_use: occurrence.field_use.as_ref().map(|field| StoredFieldUse {
                access: field.access,
                receiver: field.receiver.clone(),
                receiver_span: StoredSpan::from(&field.receiver_span),
            }),
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> Occurrence {
        Occurrence {
            owner: self.owner.map(|owner| owner.decode(binding)),
            owner_span: self.owner_span.into(),
            target: self.target.decode(binding),
            import_span: decode_span(self.import_span),
            candidates: decode_refs(self.candidates, binding),
            span: self.span.into(),
            kind: self.kind,
            confidence: self.confidence,
            field_use: self.field_use.map(|field| FieldUse {
                access: field.access,
                receiver: field.receiver,
                receiver_span: field.receiver_span.into(),
            }),
        }
    }
}

/// A written path is the source text ending at the name, so it starts its
/// byte length before the occurrence's end.
fn path_start(span: &TextSpan, path: &str) -> u32 {
    span.end_byte.saturating_sub(u32::try_from(path.len()).unwrap_or(u32::MAX))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredCoverage {
    owner: Option<StoredRef>,
    span: StoredSpan,
    state: CoverageState,
    reasons: Vec<LimitReason>,
}

impl StoredCoverage {
    fn encode(coverage: &ReferenceCoverage, links: &LinkTable) -> Result<Self, EncodeError> {
        Ok(Self {
            owner: coverage.owner.as_ref().map(|owner| StoredRef::encode(owner, links)).transpose()?,
            span: StoredSpan::from(&coverage.span),
            state: coverage.state,
            reasons: coverage.reasons.clone(),
        })
    }

    fn decode(self, binding: &mut Binding<'_>) -> ReferenceCoverage {
        ReferenceCoverage {
            owner: self.owner.map(|owner| owner.decode(binding)),
            span: self.span.into(),
            state: self.state,
            reasons: self.reasons,
        }
    }
}
