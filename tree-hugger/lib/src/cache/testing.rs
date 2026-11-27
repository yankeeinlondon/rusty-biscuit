//! Test access to the stored form of analyses, for suites that corrupt or
//! forge stored data and check that every damaged value is refused. Not a
//! stable API: it exposes the storage layout as it is.
//!
//! [`read_analysis`] gives an analysis as JSON: `coverage`, `generation`
//! and, per section present, its stored value under the section's name
//! (`items`, `locals`, `imports`, `occurrences`, `diagnostics`,
//! `comparison`). Links to
//! records are locators (`{"kind", "qualified_name", "ordinal"}`), never IDs.
//! [`write_analysis`] stores such a value back with valid framing, so an
//! edit reaches the reader's semantic checks rather than its checksum.

use std::path::Path;

use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

use super::sections::ItemsSection;
use super::storage::records::{StoredDiagnostics, StoredRecordSet};
use super::storage::evidence::{StoredImports, StoredReferenceEvidence};
use super::storage::comparison::StoredComparison;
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
    }
}

/// Stores `value` (as [`read_analysis`] gives it) as analysis `key`: its
/// coverage, and exactly the sections it names, each framed validly, at its
/// generation. Sections it does not name are deleted. Index rows are left as
/// they are.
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
        connection.execute(
            "UPDATE analysis SET coverage = ?2, generation = ?3 WHERE key = ?1",
            params![analysis.0.as_slice(), coverage, generation],
        )?;
        connection.execute("DELETE FROM section WHERE analysis_key = ?1", params![analysis.0.as_slice()])?;
        for (kind, frame) in &frames {
            insert_frame(connection, analysis, *kind, storage::SECTION_WIRE_VERSION, generation, frame)?;
        }
        Ok(())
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
///   analysis order, locals put back at their slots)
/// - `imports`, `exports`, `reexports` and `import_inventory`
/// - `occurrences` and `reference_coverage`, only when that section exists
/// - `diagnostics` and `diagnostics_section_fingerprint`, only when that
///   section exists
/// - `comparison`, the stored comparison section, only when it exists
pub fn read_entry(db: &Path) -> Value {
    flatten(&read_analysis(db, &only_analysis_key(db)))
}

/// Stores `entry` (as [`read_entry`] gives it) as the only stored analysis.
/// Records whose `scope` is `Local` go to the `Locals` section and the rest
/// to `Items`, with the slots recomputed; the evidence, diagnostics and
/// comparison sections exist exactly when their keys are present.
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
    let locals = analysis["locals"]["records"].as_array().cloned().unwrap_or_default();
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
    entry
}

fn unflatten(entry: &Value) -> Value {
    let local = serde_json::to_value(crate::shared::SymbolScope::Local).expect("a scope value");
    let records = entry["records"].as_array().cloned().unwrap_or_default();
    let mut items = Vec::new();
    let mut locals = Vec::new();
    let mut slots = Vec::new();
    for (position, record) in records.into_iter().enumerate() {
        if record["scope"] == local {
            slots.push(position);
            locals.push(record);
        } else {
            items.push(record);
        }
    }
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
        "locals": set(locals),
        "imports": {
            "imports": entry["imports"],
            "exports": entry["exports"],
            "reexports": entry["reexports"],
            "import_inventory": entry["import_inventory"],
        },
    });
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
    analysis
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
