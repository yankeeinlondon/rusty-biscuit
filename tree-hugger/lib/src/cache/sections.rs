//! One analysis as the sections the database stores, and back.
//!
//! Records are split by scope: item and member records in the `Items`
//! section, locals in `Locals`, so the common declaration commands decode a
//! third of the records. `Items` also holds where each local sits among the
//! file's records, so a reader that loads both rebuilds the analysis order
//! exactly. A record's documentation and its metrics facet are not part of
//! it: the `Docs` and `Metrics` sections hold them per record, for the
//! queries that ask for them. Which sections exist follows from the
//! coverage: `Items`, `Locals`, `Imports` and `Docs` always (every analysis
//! holds the documentation and imports), `Metrics` exactly under the
//! metrics capability, `Occurrences` exactly under occurrences,
//! `Diagnostics` exactly under diagnostics, `Comparison` exactly under
//! comparison, `InputReads` exactly under input reads. A computed-empty section is a row holding empty lists; a
//! section the coverage does not imply is no row.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::storage::comparison::StoredComparison;
use super::storage::evidence::{StoredImports, StoredReferenceEvidence};
use super::storage::input_reads::StoredInputReads;
use super::storage::records::{
    StoredDiagnostics, StoredDocsSection, StoredMetrics, StoredMetricsSection, StoredRecordDocs, StoredRecordSet,
};
use super::storage::{self, Binding, DecodeError, EncodeError, Frame, LinkTable};
use super::store::{Coverage, Projections, SectionKind};
use crate::analysis::name_identity;
use crate::change::ComparisonFacts;
use crate::package::references::input_reads::InputReadFact;
use crate::file::query::Capability;
use crate::shared::{
    Diagnostic, ExportRecord, FileSymbolIndex, ImportRecord, Occurrence, ReexportReport, ReferenceCoverage,
    SymbolRecord, SymbolScope,
};

/// The `Items` section: item and member records, and the positions the
/// `Locals` records take among all of the file's records.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ItemsSection {
    pub(crate) records: StoredRecordSet,
    /// Strictly ascending positions in the full record list, one per local.
    pub(crate) local_slots: Vec<u32>,
    /// [`FileSymbolIndex::parsed_with_recovery`]. Absent from a test
    /// helper's JSON means `false`; the postcard frame always holds it.
    #[serde(default)]
    pub(crate) parsed_with_recovery: bool,
}

/// The sections `coverage` implies.
pub(crate) fn implied_sections(coverage: &Coverage) -> BTreeSet<SectionKind> {
    let mut sections = BTreeSet::from([SectionKind::Items, SectionKind::Locals, SectionKind::Imports, SectionKind::Docs]);
    if coverage.capabilities.contains(&Capability::Metrics) {
        sections.insert(SectionKind::Metrics);
    }
    if coverage.capabilities.contains(&Capability::Occurrences) {
        sections.insert(SectionKind::Occurrences);
    }
    if coverage.capabilities.contains(&Capability::Diagnostics) {
        sections.insert(SectionKind::Diagnostics);
    }
    if coverage.capabilities.contains(&Capability::Comparison) {
        sections.insert(SectionKind::Comparison);
    }
    if coverage.capabilities.contains(&Capability::InputReads) {
        sections.insert(SectionKind::InputReads);
    }
    sections
}

/// Encodes `index`, a result of exactly `coverage`, into the sections
/// `coverage` implies.
pub(crate) fn encode_sections(
    index: &FileSymbolIndex,
    coverage: &Coverage,
    links: &LinkTable,
) -> Result<Vec<(SectionKind, Frame)>, EncodeError> {
    let implied = implied_sections(coverage);
    let mut local_slots = Vec::new();
    for (position, record) in index.symbols.iter().enumerate() {
        if record.scope == SymbolScope::Local {
            local_slots.push(u32::try_from(position).map_err(|_| EncodeError("too many records".into()))?);
        }
    }
    let (locals, items): (Vec<&SymbolRecord>, Vec<&SymbolRecord>) =
        index.symbols.iter().partition(|record| record.scope == SymbolScope::Local);
    let mut sections = vec![
        (
            SectionKind::Items,
            storage::encode(&ItemsSection {
                records: StoredRecordSet::encode(items.iter().copied(), links)?,
                local_slots,
                parsed_with_recovery: index.parsed_with_recovery,
            })?,
        ),
        (SectionKind::Locals, storage::encode(&StoredRecordSet::encode(locals.iter().copied(), links)?)?),
        (
            SectionKind::Imports,
            storage::encode(&StoredImports::encode(&index.imports, &index.exports, index.reexports.as_ref(), links)?)?,
        ),
        (
            SectionKind::Docs,
            storage::encode(&StoredDocsSection::encode(&items, &locals, StoredRecordDocs::encode)?)?,
        ),
    ];
    if implied.contains(&SectionKind::Metrics) {
        if index.symbols.iter().any(|record| record.metrics.is_none()) {
            return Err(EncodeError("a record without metrics under the metrics capability".into()));
        }
        sections.push((
            SectionKind::Metrics,
            storage::encode(&StoredMetricsSection::encode(&items, &locals, StoredMetrics::encode)?)?,
        ));
    } else if index.symbols.iter().any(|record| record.metrics.is_some()) {
        return Err(EncodeError("metrics without the metrics capability".into()));
    }
    if implied.contains(&SectionKind::Occurrences) {
        let evidence = StoredReferenceEvidence::encode(&index.occurrences, &index.reference_coverage, links)?;
        sections.push((SectionKind::Occurrences, storage::encode(&evidence)?));
    } else if !index.occurrences.is_empty() || !index.reference_coverage.is_empty() {
        return Err(EncodeError("occurrences without the occurrences capability".into()));
    }
    match &coverage.diagnostics_fingerprint {
        Some(fingerprint) => {
            let diagnostics = StoredDiagnostics::encode(fingerprint, &index.diagnostics)?;
            sections.push((SectionKind::Diagnostics, storage::encode(&diagnostics)?));
        }
        None if !index.diagnostics.is_empty() => {
            return Err(EncodeError("diagnostics without the diagnostics capability".into()));
        }
        None => {}
    }
    match (&index.comparison, implied.contains(&SectionKind::Comparison)) {
        (Some(facts), true) => {
            sections.push((SectionKind::Comparison, storage::encode(&StoredComparison::encode(facts))?));
        }
        (None, false) => {}
        (Some(_), false) => return Err(EncodeError("comparison facts without the comparison capability".into())),
        (None, true) => return Err(EncodeError("the comparison capability without comparison facts".into())),
    }
    match (&index.input_reads, implied.contains(&SectionKind::InputReads)) {
        (Some(reads), true) => {
            sections.push((SectionKind::InputReads, storage::encode(&StoredInputReads::encode(reads))?));
        }
        (None, false) => {}
        (Some(_), false) => return Err(EncodeError("input reads without the input reads capability".into())),
        (None, true) => return Err(EncodeError("the input reads capability without input reads".into())),
    }
    Ok(sections)
}

/// The sections of one analysis as read and decoded; each is `None` when it
/// was not read.
#[derive(Debug, Default)]
pub(crate) struct DecodedSections {
    pub(crate) items: Option<(Vec<SymbolRecord>, Vec<u32>)>,
    /// The Items section's parse fact; `false` until it is read.
    pub(crate) parsed_with_recovery: bool,
    pub(crate) locals: Option<Vec<SymbolRecord>>,
    pub(crate) imports: Option<ImportsPart>,
    pub(crate) evidence: Option<EvidencePart>,
    pub(crate) diagnostics: Option<(String, Vec<Diagnostic>)>,
    pub(crate) comparison: Option<ComparisonFacts>,
    pub(crate) input_reads: Option<Vec<InputReadFact>>,
    pub(crate) docs: Option<StoredDocsSection>,
    pub(crate) metrics: Option<StoredMetricsSection>,
}

#[derive(Debug)]
pub(crate) struct ImportsPart {
    pub(crate) imports: Vec<ImportRecord>,
    pub(crate) exports: Vec<ExportRecord>,
    pub(crate) reexports: Option<ReexportReport>,
    pub(crate) import_inventory: String,
}

#[derive(Debug)]
pub(crate) struct EvidencePart {
    pub(crate) occurrences: Vec<Occurrence>,
    pub(crate) path_starts: Vec<Option<u32>>,
    pub(crate) import_starts: Vec<Option<u32>>,
    pub(crate) reference_coverage: Vec<ReferenceCoverage>,
}

/// Decodes one section's frame into `into`.
pub(crate) fn decode_section(
    kind: SectionKind,
    frame: &Frame,
    binding: &mut Binding<'_>,
    into: &mut DecodedSections,
) -> Result<(), DecodeError> {
    match kind {
        SectionKind::Items => {
            let section: ItemsSection = storage::decode(frame)?;
            let records = section.records.decode(binding)?;
            if records.iter().any(|record| record.scope == SymbolScope::Local) {
                return Err(DecodeError::new("a local record in the items section"));
            }
            into.items = Some((records, section.local_slots));
            into.parsed_with_recovery = section.parsed_with_recovery;
        }
        SectionKind::Locals => {
            let records = storage::decode::<StoredRecordSet>(frame)?.decode(binding)?;
            if records.iter().any(|record| record.scope != SymbolScope::Local) {
                return Err(DecodeError::new("an item or member record in the locals section"));
            }
            into.locals = Some(records);
        }
        SectionKind::Imports => {
            let decoded = storage::decode::<StoredImports>(frame)?.decode(binding)?;
            into.imports = Some(ImportsPart {
                imports: decoded.imports,
                exports: decoded.exports,
                reexports: decoded.reexports,
                import_inventory: decoded.import_inventory,
            });
        }
        SectionKind::Occurrences => {
            let decoded = storage::decode::<StoredReferenceEvidence>(frame)?.decode(binding)?;
            into.evidence = Some(EvidencePart {
                occurrences: decoded.occurrences,
                path_starts: decoded.path_starts,
                import_starts: decoded.import_starts,
                reference_coverage: decoded.reference_coverage,
            });
        }
        SectionKind::Diagnostics => {
            into.diagnostics = Some(storage::decode::<StoredDiagnostics>(frame)?.decode()?);
        }
        SectionKind::Comparison => {
            into.comparison = Some(storage::decode::<StoredComparison>(frame)?.decode()?);
        }
        SectionKind::InputReads => {
            into.input_reads = Some(storage::decode::<StoredInputReads>(frame)?.decode()?);
        }
        // Applied to the records once every section is decoded.
        SectionKind::Docs => into.docs = Some(storage::decode(frame)?),
        SectionKind::Metrics => into.metrics = Some(storage::decode(frame)?),
    }
    Ok(())
}

/// The records in analysis order: `items` with `locals` put back at their
/// slots, or `items` alone when the locals were not read.
pub(crate) fn merge_records(
    items: Vec<SymbolRecord>,
    slots: &[u32],
    locals: Option<Vec<SymbolRecord>>,
) -> Result<Vec<SymbolRecord>, &'static str> {
    if slots.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err("local slots out of order");
    }
    let total = items.len() + slots.len();
    if slots.last().is_some_and(|&last| last as usize >= total) {
        return Err("a local slot past the last record");
    }
    let Some(locals) = locals else {
        return Ok(items);
    };
    if locals.len() != slots.len() {
        return Err("a locals section that disagrees with its slots");
    }
    let mut merged = Vec::with_capacity(total);
    let mut items = items.into_iter();
    let mut locals = locals.into_iter();
    let mut slots = slots.iter().peekable();
    for position in 0..total {
        if slots.peek().is_some_and(|&&slot| slot as usize == position) {
            slots.next();
            merged.extend(locals.next());
        } else {
            merged.extend(items.next());
        }
    }
    Ok(merged)
}

/// The index rows `index` (of `coverage`) publishes beside its sections.
pub(crate) fn projections(index: &FileSymbolIndex, coverage: &Coverage) -> Projections {
    let language = index.language;
    let normalized = |name: &str| name_identity::key(language, name).into_owned();
    let declarations = index
        .symbols
        .iter()
        .map(|record| (normalized(&record.identity.name), variant_code(&record.kind), variant_code(&record.scope)))
        .collect();
    let imports = index
        .imports
        .iter()
        .map(|import| (import.source.clone(), normalized(crate::package::references::imported_name(import))))
        .collect();
    let exports = index.exports.iter().map(|export| normalized(&export.name)).collect();
    let impl_members = index
        .symbols
        .iter()
        .filter(|record| record.scope == SymbolScope::Member)
        .filter_map(|record| {
            let container = record.identity.container_name.as_deref()?;
            Some((normalized(container), normalized(&record.identity.name)))
        })
        .collect();
    let used_names = coverage.capabilities.contains(&Capability::Occurrences).then(|| {
        let names: BTreeSet<String> =
            index.occurrences.iter().map(|occurrence| normalized(&occurrence.target.name)).collect();
        names.into_iter().collect()
    });
    Projections { declarations, imports, exports, impl_members, used_names }
}

/// The stored code of a unit enum value: its variant index, as postcard
/// writes it (the storage wire pins test these indexes).
fn variant_code<T: Serialize>(value: &T) -> i64 {
    postcard::to_allocvec(value).ok().and_then(|bytes| bytes.first().copied()).map_or(-1, i64::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record_named(name: &str) -> SymbolRecord {
        let info = crate::shared::SymbolInfo {
            name: name.to_string(),
            qualified_name: name.to_string(),
            kind: crate::shared::SymbolKind::Function,
            language: crate::shared::ProgrammingLanguage::Rust,
            file: "a.rs".into(),
            ..test_info()
        };
        SymbolRecord::from(info)
    }

    fn test_info() -> crate::shared::SymbolInfo {
        serde_json::from_value(serde_json::json!({
            "name": "x", "kind": "Function", "scope": "Item", "qualified_name": "x",
            "range": {"start_line": 0, "start_column": 0, "end_line": 0, "end_column": 1, "start_byte": 0, "end_byte": 1},
            "language": "Rust", "file": "a.rs"
        }))
        .expect("a minimal symbol")
    }

    #[test]
    fn merging_puts_each_local_back_at_its_slot_and_refuses_bad_slots() {
        let items = vec![record_named("a"), record_named("c")];
        let locals = vec![record_named("b"), record_named("d")];
        let merged = merge_records(items.clone(), &[1, 3], Some(locals.clone())).expect("merge");
        let names: Vec<_> = merged.iter().map(|record| record.identity.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c", "d"]);

        assert_eq!(merge_records(items.clone(), &[1, 3], None).expect("items only").len(), 2);
        assert_eq!(merge_records(items.clone(), &[3, 1], Some(locals.clone())).unwrap_err(), "local slots out of order");
        assert_eq!(merge_records(items.clone(), &[1, 1], Some(locals.clone())).unwrap_err(), "local slots out of order");
        assert_eq!(merge_records(items.clone(), &[1, 4], Some(locals.clone())).unwrap_err(), "a local slot past the last record");
        assert_eq!(
            merge_records(items, &[1], Some(locals)).unwrap_err(),
            "a locals section that disagrees with its slots"
        );
    }
}
