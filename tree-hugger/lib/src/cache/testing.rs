//! Test access to the stored form of analyses, for suites that corrupt or
//! forge stored data and check that every damaged value is refused. Not a
//! stable API: it exposes the storage layout as it is.
//!
//! [`read_analysis`] gives an analysis as JSON: `coverage`, `generation`
//! and, per section present, its stored value under the section's name
//! (`items`, `locals`, `imports`, `occurrences`, `diagnostics`,
//! `comparison`, `docs`, `metrics`). Links to
//! records are locators (`{"kind", "qualified_name", "ordinal"}`), never IDs.
//! [`write_analysis`] stores such a value back with valid framing, so an
//! edit reaches the reader's semantic checks rather than its checksum.

use std::path::Path;

use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

use super::sections::ItemsSection;
use super::storage::records::{
    StoredDiagnostics, StoredDocsSection, StoredMetricsSection, StoredRecordSet, identities_digest,
};
use super::storage::evidence::{StoredImports, StoredReferenceEvidence};
use super::storage::comparison::StoredComparison;
use super::storage::input_reads::StoredInputReads;
use super::storage::{self, Frame};
use super::store::{self, AnalysisKey, Coverage, SectionKind, StoredCoverage};

/// The name a section has in [`read_analysis`].
pub fn section_name(kind: SectionKind) -> &'static str {
    match kind {
        SectionKind::Items => "items",
        SectionKind::Locals => "locals",
        SectionKind::Imports => "imports",
        SectionKind::Occurrences => "occurrences",
        SectionKind::Diagnostics => "diagnostics",
        SectionKind::Comparison => "comparison",
        SectionKind::Docs => "docs",
        SectionKind::Metrics => "metrics",
        SectionKind::InputReads => "input_reads",
    }
}

fn section_kind(name: &str) -> SectionKind {
    SectionKind::ALL
        .into_iter()
        .find(|kind| section_name(*kind) == name)
        .unwrap_or_else(|| panic!("no section named {name}"))
}

fn key(text: &str) -> AnalysisKey {
    AnalysisKey::from_hex(text).unwrap_or_else(|| panic!("not an analysis key: {text}"))
}

/// Every stored analysis key, sorted, as lowercase hex.
pub fn analysis_keys(db: &Path) -> Vec<String> {
    store::with_test_connection(db, |connection| {
        let mut statement = connection.prepare("SELECT key FROM analysis ORDER BY key")?;
        let keys = statement
            .query_map([], |row| row.get::<_, Vec<u8>>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(keys)
    })
    .expect("list analysis keys")
    .into_iter()
    .map(|bytes| bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    .collect()
}

/// The only stored analysis key; panics unless exactly one exists.
pub fn only_analysis_key(db: &Path) -> String {
    let keys = analysis_keys(db);
    assert_eq!(keys.len(), 1, "expected one stored analysis, found {keys:?}");
    keys.into_iter().next().expect("one key")
}

/// The stored analysis `key` as JSON (see the module documentation).
pub fn read_analysis(db: &Path, key_hex: &str) -> Value {
    let key = key(key_hex);
    let (generation, coverage): (i64, Vec<u8>) = store::with_test_connection(db, |connection| {
        connection.query_row(
            "SELECT generation, coverage FROM analysis WHERE key = ?1",
            params![key.0.as_slice()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    })
    .expect("read the analysis row");
    let coverage = Coverage::decode(&coverage).expect("decodable coverage");
    let mut value = json!({
        "generation": generation,
        "coverage": {
            "kinds": coverage.kinds.map(|kinds| kinds.into_iter().collect::<Vec<_>>()),
            "capabilities": coverage.capabilities.into_iter().collect::<Vec<_>>(),
            "diagnostics_fingerprint": coverage.diagnostics_fingerprint,
        },
    });
    for kind in SectionKind::ALL {
        if let Some(frame) = section_frame(db, key_hex, kind) {
            value[section_name(kind)] = decode_value(kind, &frame);
        }
    }
    value
}

fn decode_value(kind: SectionKind, frame: &Frame) -> Value {
    fn to_json<T: serde::de::DeserializeOwned + serde::Serialize>(frame: &Frame) -> Value {
        serde_json::to_value(storage::decode::<T>(frame).expect("decodable section")).expect("section JSON")
    }
    match kind {
        SectionKind::Items => to_json::<ItemsSection>(frame),
        SectionKind::Locals => to_json::<StoredRecordSet>(frame),
        SectionKind::Imports => to_json::<StoredImports>(frame),
        SectionKind::Occurrences => to_json::<StoredReferenceEvidence>(frame),
        SectionKind::Diagnostics => to_json::<StoredDiagnostics>(frame),
        SectionKind::Comparison => to_json::<StoredComparison>(frame),
        SectionKind::Docs => to_json::<StoredDocsSection>(frame),
        SectionKind::Metrics => to_json::<StoredMetricsSection>(frame),
        SectionKind::InputReads => to_json::<StoredInputReads>(frame),
    }
}

fn encode_value(kind: SectionKind, value: &Value) -> Frame {
    fn from_json<T: serde::de::DeserializeOwned + serde::Serialize>(value: &Value) -> Frame {
        let typed: T = serde_json::from_value(value.clone()).expect("a value of the section's stored type");
        storage::encode(&typed).expect("encodable section")
    }
    match kind {
        SectionKind::Items => from_json::<ItemsSection>(value),
        SectionKind::Locals => from_json::<StoredRecordSet>(value),
        SectionKind::Imports => from_json::<StoredImports>(value),
        SectionKind::Occurrences => from_json::<StoredReferenceEvidence>(value),
        SectionKind::Diagnostics => from_json::<StoredDiagnostics>(value),
        SectionKind::Comparison => from_json::<StoredComparison>(value),
        SectionKind::Docs => from_json::<StoredDocsSection>(value),
        SectionKind::Metrics => from_json::<StoredMetricsSection>(value),
        SectionKind::InputReads => from_json::<StoredInputReads>(value),
    }
}

/// Stores `value` (as [`read_analysis`] gives it) as analysis `key`: its
/// coverage, and exactly the sections it names, each framed validly, at its
/// generation. Sections it does not name are deleted. Index rows are left as
/// they are. The edit is one transaction: a commit per statement made
/// stored-data suites several times slower on Windows.
pub fn write_analysis(db: &Path, key_hex: &str, value: &Value) {
    let analysis = key(key_hex);
    let coverage = value_coverage(&value["coverage"]);
    let generation = value["generation"].as_i64().expect("an integer generation");
    let frames: Vec<(SectionKind, Frame)> = SectionKind::ALL
        .into_iter()
        .filter(|kind| value.get(section_name(*kind)).is_some())
        .map(|kind| (kind, encode_value(kind, &value[section_name(kind)])))
        .collect();
    store::with_test_connection(db, |connection| {
        let transaction = connection.unchecked_transaction()?;
        transaction.execute(
            "UPDATE analysis SET coverage = ?2, generation = ?3 WHERE key = ?1",
            params![analysis.0.as_slice(), coverage, generation],
        )?;
        transaction.execute("DELETE FROM section WHERE analysis_key = ?1", params![analysis.0.as_slice()])?;
        for (kind, frame) in &frames {
            insert_frame(&transaction, analysis, *kind, storage::SECTION_WIRE_VERSION, generation, frame)?;
        }
        transaction.commit()
    })
    .expect("write the analysis");
}

/// Coverage as JSON (`kinds`, `capabilities`, `diagnostics_fingerprint`),
/// encoded with its lists in the order given and unchecked, so a test can
/// store a coverage no writer would (unordered, repeated, empty, not closed).
fn value_coverage(value: &Value) -> Vec<u8> {
    let coverage = StoredCoverage {
        kinds: serde_json::from_value(value["kinds"].clone()).expect("coverage kinds"),
        capabilities: serde_json::from_value(value["capabilities"].clone()).expect("coverage capabilities"),
        diagnostics_fingerprint: serde_json::from_value(value["diagnostics_fingerprint"].clone())
            .expect("coverage diagnostics fingerprint"),
    };
    postcard::to_allocvec(&coverage).expect("coverage encodes")
}

fn insert_frame(
    connection: &rusqlite::Connection,
    analysis: AnalysisKey,
    kind: SectionKind,
    wire_version: u32,
    generation: i64,
    frame: &Frame,
) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT OR REPLACE INTO section (analysis_key, kind, wire_version, generation, length, checksum, payload) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            analysis.0.as_slice(),
            kind.code(),
            wire_version,
            generation,
            i64::try_from(frame.length).expect("a length SQLite holds"),
            frame.checksum.as_slice(),
            frame.payload,
        ],
    )?;
    Ok(())
}

/// A section's stored frame, if the row exists.
fn section_frame(db: &Path, key_hex: &str, kind: SectionKind) -> Option<Frame> {
    let analysis = key(key_hex);
    store::with_test_connection(db, |connection| {
        connection
            .query_row(
                "SELECT length, checksum, payload FROM section WHERE analysis_key = ?1 AND kind = ?2",
                params![analysis.0.as_slice(), kind.code()],
                |row| {
                    let length: i64 = row.get(0)?;
                    let checksum: Vec<u8> = row.get(1)?;
                    let payload: Vec<u8> = row.get(2)?;
                    Ok((length, checksum, payload))
                },
            )
            .optional()
    })
    .expect("read a section row")
    .map(|(length, checksum, payload)| Frame {
        length: u64::try_from(length).unwrap_or(u64::MAX),
        checksum: checksum.try_into().unwrap_or([0; 32]),
        payload,
    })
}

/// Raw access to one section row's columns: `length`, `checksum` (32
/// bytes), `payload`, `wire_version` and `generation` as stored.
#[derive(Debug, Clone)]
pub struct RawSection {
    pub length: i64,
    pub checksum: Vec<u8>,
    pub payload: Vec<u8>,
    pub wire_version: i64,
    pub generation: i64,
}

/// One section row exactly as stored.
pub fn raw_section(db: &Path, key_hex: &str, name: &str) -> Option<RawSection> {
    let analysis = key(key_hex);
    let kind = section_kind(name);
    store::with_test_connection(db, |connection| {
        connection
            .query_row(
                "SELECT length, checksum, payload, wire_version, generation FROM section \
                 WHERE analysis_key = ?1 AND kind = ?2",
                params![analysis.0.as_slice(), kind.code()],
                |row| {
                    Ok(RawSection {
                        length: row.get(0)?,
                        checksum: row.get(1)?,
                        payload: row.get(2)?,
                        wire_version: row.get(3)?,
                        generation: row.get(4)?,
                    })
                },
            )
            .optional()
    })
    .expect("read a section row")
}

/// Replaces one section row's columns with `raw`, unchecked.
pub fn set_raw_section(db: &Path, key_hex: &str, name: &str, raw: &RawSection) {
    let analysis = key(key_hex);
    let kind = section_kind(name);
    store::with_test_connection(db, |connection| {
        connection.execute(
            "INSERT OR REPLACE INTO section (analysis_key, kind, wire_version, generation, length, checksum, payload) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                analysis.0.as_slice(),
                kind.code(),
                raw.wire_version,
                raw.generation,
                raw.length,
                raw.checksum,
                raw.payload
            ],
        )?;
        Ok(())
    })
    .expect("write a section row");
}

/// A section's postcard bytes (decompressed and checksum-verified).
pub fn section_bytes(db: &Path, key_hex: &str, name: &str) -> Option<Vec<u8>> {
    let frame = section_frame(db, key_hex, section_kind(name))?;
    Some(storage::decompress(&frame).expect("a well-framed section"))
}

/// Stores `bytes` as a section's postcard bytes, framed validly, so the
/// reader's decoder (not its checksum) sees them.
pub fn set_section_bytes(db: &Path, key_hex: &str, name: &str, bytes: &[u8]) {
    let raw = raw_section(db, key_hex, name).expect("an existing section");
    let frame = storage::frame_bytes(bytes).expect("framed bytes");
    set_raw_section(
        db,
        key_hex,
        name,
        &RawSection {
            length: i64::try_from(frame.length).expect("a length SQLite holds"),
            checksum: frame.checksum.to_vec(),
            payload: frame.payload,
            ..raw
        },
    );
}

/// The coverage blob of analysis `key`, as stored.
pub fn coverage_bytes(db: &Path, key_hex: &str) -> Vec<u8> {
    let analysis = key(key_hex);
    store::with_test_connection(db, |connection| {
        connection.query_row("SELECT coverage FROM analysis WHERE key = ?1", params![analysis.0.as_slice()], |row| {
            row.get(0)
        })
    })
    .expect("read the coverage")
}

/// Replaces the coverage blob of analysis `key`, unchecked.
pub fn set_coverage_bytes(db: &Path, key_hex: &str, bytes: &[u8]) {
    let analysis = key(key_hex);
    store::with_test_connection(db, |connection| {
        connection.execute("UPDATE analysis SET coverage = ?2 WHERE key = ?1", params![analysis.0.as_slice(), bytes])?;
        Ok(())
    })
    .expect("write the coverage");
}

/// Runs `sql` (one or more statements) on a plain connection to `db`, for
/// metadata edits the helpers above do not name.
pub fn execute(db: &Path, sql: &str) {
    store::with_test_connection(db, |connection| connection.execute_batch(sql)).expect("run test SQL");
}

/// The value of one integer `sql` query on `db`.
pub fn query_i64(db: &Path, sql: &str) -> i64 {
    store::with_test_connection(db, |connection| connection.query_row(sql, [], |row| row.get(0))).expect("run test SQL")
}

/// The only stored analysis as one flat entry, the layout the cache suites
/// edit:
///
/// - `generation`, `covered_kinds` (`"all"` or a kind list),
///   `completed_capabilities` and `diagnostics_fingerprint` from the
///   analysis row's coverage
/// - `extractor`, `extractor_version` and `records` (every stored record, in
///   analysis order, locals put back at their slots), each with its `docs`
///   from the `Docs` section, the payload's doc comments back in its
///   `kind_data` objects (as `docs`, or as a `doc_slots` list when they do
///   not fit it), and its `metrics` from the `Metrics` section, when that
///   section exists
/// - `imports`, `exports`, `reexports` and `import_inventory`
/// - `occurrences` and `reference_coverage`, only when that section exists
/// - `diagnostics` and `diagnostics_section_fingerprint`, only when that
///   section exists
/// - `comparison`, the stored comparison section, only when it exists
/// - `input_reads`, the stored input reads section, only when it exists
pub fn read_entry(db: &Path) -> Value {
    flatten(&read_analysis(db, &only_analysis_key(db)))
}

/// Stores `entry` (as [`read_entry`] gives it) as the only stored analysis.
/// Records whose `scope` is `Local` go to the `Locals` section and the rest
/// to `Items`, with the slots recomputed; their `docs` and payload doc
/// comments (a `doc_slots` list, else the `docs` of their `kind_data`
/// objects) go to the `Docs` section and their `metrics` to the `Metrics` section, with the
/// identity digests recomputed. Each of those two exists when a record
/// carries its key (or, with no records, when the coverage names its
/// capability); the evidence, diagnostics, comparison and input reads
/// sections exist exactly when their keys are present.
pub fn write_entry(db: &Path, entry: &Value) {
    write_analysis(db, &only_analysis_key(db), &unflatten(entry));
}

/// [`read_entry`] of analysis `key`, for a database holding several.
pub fn read_entry_at(db: &Path, key_hex: &str) -> Value {
    flatten(&read_analysis(db, key_hex))
}

/// [`write_entry`] to analysis `key`, for a database holding several.
pub fn write_entry_at(db: &Path, key_hex: &str, entry: &Value) {
    write_analysis(db, key_hex, &unflatten(entry));
}

fn flatten(analysis: &Value) -> Value {
    let coverage = &analysis["coverage"];
    let items = &analysis["items"];
    let mut records: Vec<Value> = items["records"]["records"].as_array().cloned().unwrap_or_default();
    let mut locals = analysis["locals"]["records"].as_array().cloned().unwrap_or_default();
    for (records, scope) in [(&mut records, "items"), (&mut locals, "locals")] {
        if let Some(docs) = analysis.get("docs") {
            let entries = docs[scope].as_array().cloned().unwrap_or_default();
            for (record, entry) in records.iter_mut().zip(entries) {
                record["docs"] = entry["docs"].clone();
                let slots = entry["slots"].as_array().cloned().unwrap_or_default();
                // Each payload doc comment goes back into its payload object;
                // slots that do not fit the payload stay a list.
                if !put_doc_slots(&mut record["kind_data"], slots) {
                    record["doc_slots"] = entry["slots"].clone();
                }
            }
        }
        if let Some(metrics) = analysis.get("metrics") {
            let entries = metrics[scope].as_array().cloned().unwrap_or_default();
            for (record, entry) in records.iter_mut().zip(entries) {
                record["metrics"] = entry;
            }
        }
    }
    let slots: Vec<usize> = items["local_slots"]
        .as_array()
        .map(|slots| slots.iter().filter_map(Value::as_u64).map(|slot| slot as usize).collect())
        .unwrap_or_default();
    for (slot, local) in slots.into_iter().zip(locals) {
        records.insert(slot.min(records.len()), local);
    }
    let imports = &analysis["imports"];
    let mut entry = json!({
        "generation": analysis["generation"],
        "covered_kinds": if coverage["kinds"].is_null() { json!("all") } else { coverage["kinds"].clone() },
        "completed_capabilities": coverage["capabilities"],
        "diagnostics_fingerprint": coverage["diagnostics_fingerprint"],
        "extractor": items["records"]["extractor"],
        "extractor_version": items["records"]["extractor_version"],
        "records": records,
        "imports": imports["imports"],
        "exports": imports["exports"],
        "reexports": imports["reexports"],
        "import_inventory": imports["import_inventory"],
    });
    if let Some(recovered) = items.get("parsed_with_recovery") {
        entry["parsed_with_recovery"] = recovered.clone();
    }
    if let Some(evidence) = analysis.get("occurrences") {
        entry["occurrences"] = evidence["occurrences"].clone();
        entry["reference_coverage"] = evidence["reference_coverage"].clone();
    }
    if let Some(diagnostics) = analysis.get("diagnostics") {
        entry["diagnostics"] = diagnostics["diagnostics"].clone();
        entry["diagnostics_section_fingerprint"] = diagnostics["fingerprint"].clone();
    }
    if let Some(comparison) = analysis.get("comparison") {
        entry["comparison"] = comparison.clone();
    }
    if let Some(reads) = analysis.get("input_reads") {
        entry["input_reads"] = reads.clone();
    }
    entry
}

fn unflatten(entry: &Value) -> Value {
    let local = serde_json::to_value(crate::shared::SymbolScope::Local).expect("a scope value");
    let mut records = entry["records"].as_array().cloned().unwrap_or_default();
    let names_capability = |name: &str| {
        records.is_empty()
            && entry["completed_capabilities"].as_array().is_some_and(|capabilities| capabilities.iter().any(|c| c == name))
    };
    let has_docs = names_capability("documentation") || records.iter().any(|record| record.get("docs").is_some());
    let has_metrics = names_capability("metrics") || records.iter().any(|record| record.get("metrics").is_some());
    let mut docs = Vec::new();
    let mut metrics = Vec::new();
    for record in &mut records {
        let object = record.as_object_mut().expect("a record object");
        let slots = match object.remove("doc_slots") {
            Some(slots) => slots,
            None => Value::Array(object.get_mut("kind_data").map(take_doc_slots).unwrap_or_default()),
        };
        docs.push(json!({ "docs": object.remove("docs").unwrap_or(Value::Null), "slots": slots }));
        metrics.push(object.remove("metrics").unwrap_or(Value::Null));
    }
    let mut items = Vec::new();
    let mut locals = Vec::new();
    let mut slots = Vec::new();
    let mut item_entries = (Vec::new(), Vec::new());
    let mut local_entries = (Vec::new(), Vec::new());
    for (position, ((record, docs), metrics)) in records.into_iter().zip(docs).zip(metrics).enumerate() {
        let entries = if record["scope"] == local { &mut local_entries } else { &mut item_entries };
        entries.0.push(docs);
        entries.1.push(metrics);
        if record["scope"] == local {
            slots.push(position);
            locals.push(record);
        } else {
            items.push(record);
        }
    }
    let identities = (has_docs || has_metrics).then(|| (identity_of(&items), identity_of(&locals)));
    let set = |records: Vec<Value>| {
        json!({
            "extractor": entry["extractor"],
            "extractor_version": entry["extractor_version"],
            "records": records,
        })
    };
    let mut analysis = json!({
        "generation": entry["generation"],
        "coverage": {
            "kinds": if entry["covered_kinds"] == "all" { Value::Null } else { entry["covered_kinds"].clone() },
            "capabilities": entry["completed_capabilities"],
            "diagnostics_fingerprint": entry["diagnostics_fingerprint"],
        },
        "items": { "records": set(items), "local_slots": slots },
        "imports": {
            "imports": entry["imports"],
            "exports": entry["exports"],
            "reexports": entry["reexports"],
            "import_inventory": entry["import_inventory"],
        },
    });
    if let Some(recovered) = entry.get("parsed_with_recovery") {
        analysis["items"]["parsed_with_recovery"] = recovered.clone();
    }
    let facet = |items: Vec<Value>, locals: Vec<Value>| {
        let (item_identity, local_identity) = identities.clone().expect("identities of the records");
        json!({ "items": items, "items_identity": item_identity, "locals": locals, "locals_identity": local_identity })
    };
    if has_docs {
        analysis["docs"] = facet(item_entries.0, local_entries.0);
    }
    if has_metrics {
        analysis["metrics"] = facet(item_entries.1, local_entries.1);
    }
    analysis["locals"] = set(locals);
    if entry.get("occurrences").is_some() {
        analysis["occurrences"] = json!({
            "occurrences": entry["occurrences"],
            "reference_coverage": entry["reference_coverage"],
        });
    }
    if let Some(diagnostics) = entry.get("diagnostics") {
        let fingerprint = entry.get("diagnostics_section_fingerprint").unwrap_or(&entry["diagnostics_fingerprint"]);
        analysis["diagnostics"] = json!({ "fingerprint": fingerprint, "diagnostics": diagnostics });
    }
    if let Some(comparison) = entry.get("comparison") {
        analysis["comparison"] = comparison.clone();
    }
    if let Some(reads) = entry.get("input_reads") {
        analysis["input_reads"] = reads.clone();
    }
    analysis
}

/// The payload objects of a stored `kind_data` value whose `docs` are its doc
/// slots, visited in `SymbolKindData::doc_slots` order.
fn visit_doc_slots(kind_data: &mut Value, visit: &mut dyn FnMut(&mut serde_json::Map<String, Value>)) {
    let Some((variant, data)) = kind_data.as_object_mut().and_then(|object| object.iter_mut().next()) else { return };
    let each = |list: &mut Value, visit: &mut dyn FnMut(&mut serde_json::Map<String, Value>)| {
        for object in list.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
            visit(object);
        }
    };
    match variant.as_str() {
        "Function" => each(&mut data["parameters"], visit),
        "Type" => each(&mut data["fields"], visit),
        "Enum" => {
            for variant in data["variants"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
                visit(variant);
                if let Some(fields) = variant.get_mut("struct_fields") {
                    each(fields, visit);
                }
            }
        }
        "Field" => {
            if let Some(field) = data.as_object_mut() {
                visit(field);
            }
        }
        _ => {}
    }
}

/// Removes the `docs` of every doc slot of `kind_data`, in order.
fn take_doc_slots(kind_data: &mut Value) -> Vec<Value> {
    let mut slots = Vec::new();
    visit_doc_slots(kind_data, &mut |object| slots.push(object.remove("docs").unwrap_or(Value::Null)));
    slots
}

/// Writes `slots` as the `docs` of `kind_data`'s doc slots; `false`, with
/// nothing written, when their number differs.
fn put_doc_slots(kind_data: &mut Value, slots: Vec<Value>) -> bool {
    let mut count = 0;
    visit_doc_slots(kind_data, &mut |_| count += 1);
    if count != slots.len() {
        return false;
    }
    let mut slots = slots.into_iter();
    visit_doc_slots(kind_data, &mut |object| {
        object.insert("docs".to_owned(), slots.next().unwrap_or(Value::Null));
    });
    true
}

/// The identity digest of stored records as JSON, as the `Docs` and
/// `Metrics` sections hold it.
fn identity_of(records: &[Value]) -> Vec<u8> {
    let identities: Vec<(crate::shared::SymbolKindV2, String, u32)> = records
        .iter()
        .map(|record| {
            let kind = serde_json::from_value(record["kind"].clone()).expect("a record kind");
            let name = record["identity"]["qualified_name"].as_str().expect("a qualified name").to_owned();
            let ordinal = record["ordinal"].as_u64().and_then(|ordinal| u32::try_from(ordinal).ok()).expect("an ordinal");
            (kind, name, ordinal)
        })
        .collect();
    identities_digest(identities.iter().map(|(kind, name, ordinal)| (*kind, name.as_str(), *ordinal))).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_entry_round_trips_with_locals_at_their_slots() {
        let local = serde_json::to_value(crate::shared::SymbolScope::Local).expect("scope");
        let item = serde_json::to_value(crate::shared::SymbolScope::Item).expect("scope");
        let analysis = json!({
            "generation": 3,
            "coverage": { "kinds": null, "capabilities": [], "diagnostics_fingerprint": null },
            "items": {
                "records": { "extractor": "e", "extractor_version": "1", "records": [{"scope": item, "n": 0}, {"scope": item, "n": 2}] },
                "local_slots": [1],
            },
            "locals": { "extractor": "e", "extractor_version": "1", "records": [{"scope": local, "n": 1}] },
            "imports": { "imports": [], "exports": [], "reexports": null, "import_inventory": "x" },
        });
        let entry = flatten(&analysis);
        let order: Vec<_> = entry["records"].as_array().expect("records").iter().map(|r| r["n"].clone()).collect();
        assert_eq!(order, [json!(0), json!(1), json!(2)]);
        assert_eq!(entry["covered_kinds"], "all");
        assert!(entry.get("occurrences").is_none());
        assert_eq!(unflatten(&entry), analysis);
    }
}
