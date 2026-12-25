//! Strict authored-state normalization for Sequence Plus.
//!
//! Turns a raw list of authored items (scalars or objects) into a
//! [`SequencePlan`] of generated [`StepState`]s: every scalar becomes
//! `{name: <string>}`, every step gains a collision-free `id`, one-based
//! `index`, `count`, `is_first`/`is_last`, and the shared `sequence_id`
//! invocation token. Executable fields are detected and validated for
//! exclusivity; authored state colliding with a reserved key is rejected.
//!
//! Both normalization contracts live here and are selected by the source's
//! provenance ([`SequenceSource::strictness`]): lists authored *for* sequences
//! stay strict, while foreign data (arbitrary files, expressions, shell output)
//! coerces number/boolean scalars to string names and gives nameless objects
//! their one-based ordinal. A `null` item is a typed error either way.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

use super::super::authored_order::AuthoredOrder;
use super::super::error::{CompositionError, SequenceSite};
use super::super::json_util::json_type_name;
use super::model::{
    ExecutableField, SequencePlan, SequenceSource, SequenceStep, StepExecutable, StepState,
    Strictness,
};
use super::reserved;

/// A process-local monotonic counter folded into every `sequence_id` payload so
/// two invocations sharing an identical path/state/timestamp still differ.
static INVOCATION_COUNTER: AtomicU64 = AtomicU64::new(0);

/// An item parsed from the authored list, before identity/position generation.
struct ParsedStep {
    name: String,
    raw_state: Value,
    extra: Map<String, Value>,
    executable: Option<StepExecutable>,
}

/// Normalize an authored list into a [`SequencePlan`].
///
/// `invocation_path` is the resolved path of the document that invoked the
/// sequence; it seeds the `sequence_id` payload.
///
/// Strictness is derived from the source. An empty list is a valid no-op.
///
/// ## Errors
///
/// Returns typed [`CompositionError`] variants for a
/// non-scalar non-object item, a `null` item, an object missing a string `name`
/// under [`Strictness::Strict`], more than one executable field, a task option
/// its executable and authored form do not take, or an authored state key
/// colliding with the reserved catalog.
pub fn normalize_plan(
    items: &[Value],
    source: SequenceSource,
    invocation_path: &Path,
    document_fail_fast: bool,
) -> Result<SequencePlan, CompositionError> {
    normalize_plan_at(items, source, invocation_path, document_fail_fast, "sequence")
}

/// [`normalize_plan`] for a list authored at `list_property` in the file that
/// declares it (`sequence`, `sequence[1].sequence`, or empty for a file whose
/// root is the list), which locates task-grammar diagnostics. That file is
/// `source`'s path for a referenced source, otherwise `invocation_path`.
///
/// ## Errors
///
/// As [`normalize_plan`].
pub fn normalize_plan_at(
    items: &[Value],
    source: SequenceSource,
    invocation_path: &Path,
    document_fail_fast: bool,
    list_property: &str,
) -> Result<SequencePlan, CompositionError> {
    let strictness = source.strictness();
    // Task grammar names the file that holds the list, which for a
    // referenced source is not the invoking document.
    let declaring_path = match &source {
        SequenceSource::External { path } | SequenceSource::DataFile { path, .. } => path.as_path(),
        _ => invocation_path,
    };
    let parsed: Vec<ParsedStep> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let property = format!("{list_property}[{index}]");
            parse_item(index, item, strictness, declaring_path, &property, true)
        })
        .collect::<Result<_, _>>()?;
    Ok(assemble_plan(parsed, source, invocation_path, document_fail_fast))
}

/// One authored item [`normalize_plan_recovering_at`] could not read, with
/// its zero-based position in the authored list.
#[derive(Debug)]
pub struct ItemFailure {
    /// The item's zero-based position in the authored list.
    pub index: usize,
    /// Why it could not be read.
    pub error: CompositionError,
}

/// A plan built from the items of a list that could be read, and why the
/// others could not.
#[derive(Debug)]
pub struct RecoveredPlan {
    /// The readable items, in authored order. Generated state (`id`,
    /// `index`, `count`) describes this plan, not the authored list.
    pub plan: SequencePlan,
    /// `ordinals[i]` is the authored position of `plan.steps[i]`.
    pub ordinals: Vec<usize>,
    /// The unreadable items, in authored order.
    pub failures: Vec<ItemFailure>,
}

impl RecoveredPlan {
    /// A plan read with nothing set aside.
    #[must_use]
    pub fn whole(plan: SequencePlan) -> Self {
        let ordinals = (0..plan.steps.len()).collect();
        Self { plan, ordinals, failures: Vec::new() }
    }
}

/// [`normalize_plan_at`] that sets an unreadable item aside instead of
/// failing the list, for a check that reports every item: each item is read
/// exactly as [`normalize_plan_at`] reads it.
#[must_use]
pub fn normalize_plan_recovering_at(
    items: &[Value],
    source: SequenceSource,
    invocation_path: &Path,
    document_fail_fast: bool,
    list_property: &str,
) -> RecoveredPlan {
    normalize_plan_with_refusals(items, source, invocation_path, document_fail_fast, list_property, Vec::new())
}

pub(super) fn normalize_plan_with_refusals(
    items: &[Value],
    source: SequenceSource,
    invocation_path: &Path,
    document_fail_fast: bool,
    list_property: &str,
    mut failures: Vec<ItemFailure>,
) -> RecoveredPlan {
    let excluded: std::collections::BTreeSet<_> = failures.iter().map(|failure| failure.index).collect();
    let strictness = source.strictness();
    let declaring_path = match &source {
        SequenceSource::External { path } | SequenceSource::DataFile { path, .. } => path.clone(),
        _ => invocation_path.to_path_buf(),
    };
    let mut parsed = Vec::with_capacity(items.len());
    let mut ordinals = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        if excluded.contains(&index) {
            continue;
        }
        let property = format!("{list_property}[{index}]");
        // Each item is judged alone; its legs and nested items are read,
        // and judged, one by one where the walk reaches them.
        match parse_item(index, item, strictness, &declaring_path, &property, false) {
            Ok(step) => {
                parsed.push(step);
                ordinals.push(index);
            }
            Err(error) => failures.push(ItemFailure { index, error }),
        }
    }
    failures.sort_by_key(|failure| failure.index);
    let plan = assemble_plan(parsed, source, invocation_path, document_fail_fast);
    RecoveredPlan { plan, ordinals, failures }
}

/// The plan of `parsed` items: generated ids, positions, and the shared
/// `sequence_id`.
fn assemble_plan(
    parsed: Vec<ParsedStep>,
    source: SequenceSource,
    invocation_path: &Path,
    document_fail_fast: bool,
) -> SequencePlan {
    let metadata = darkmatter::markdown::lists::allocate_row_metadata(parsed.iter().map(|p| p.name.as_str()));
    let ids: Vec<String> = metadata.iter().map(|row| row.id.clone()).collect();
    let sequence_id = generate_sequence_id(invocation_path, &ids);
    assemble_plan_with(parsed, metadata, source, sequence_id, document_fail_fast)
}

/// The plan of `parsed` items with their generated fields (`metadata`,
/// one per item) and the invocation token `sequence_id`.
fn assemble_plan_with(
    parsed: Vec<ParsedStep>,
    metadata: Vec<darkmatter::markdown::lists::RowMetadata>,
    source: SequenceSource,
    sequence_id: String,
    document_fail_fast: bool,
) -> SequencePlan {
    let steps = parsed
        .into_iter()
        .zip(metadata)
        .enumerate()
        .map(|(index, (parsed, metadata))| {
            let state = StepState {
                name: parsed.name.clone(),
                id: metadata.id,
                sequence_id: sequence_id.clone(),
                is_first: metadata.is_first,
                is_last: metadata.is_last,
                index: metadata.index,
                count: metadata.count,
                extra: parsed.extra,
            };
            SequenceStep {
                index,
                name: parsed.name,
                raw_state: parsed.raw_state,
                state,
                executable: parsed.executable,
            }
        })
        .collect();

    SequencePlan {
        source,
        steps,
        document_fail_fast,
        sequence_id,
        // The caller owns provenance: only it knows which document declared the
        // list and whether that document recorded authored key order at all.
        authored: AuthoredOrder::default(),
        document_scope: None,
    }
}

/// The plan of a list's rendered rows ([`RenderedRow`]): each completed row,
/// less the fields the renderer generated, is read by the same grammar and
/// partitioner as an authored item ([`normalize_plan_at`]), located at
/// `list_property[ordinal]` in `declaring_path`. The generated fields
/// (`id`, `index`, `count`, `is_first`, `is_last`) are the renderer's, never
/// refused as reserved state; `sequence_id` is the invocation token the rows
/// were rendered (and their `$state` judged) with.
///
/// With `recover`, a row the grammar refuses is set aside as an
/// [`ItemFailure`] at its authored ordinal, each row is judged shallowly (as
/// [`normalize_plan_recovering_at`] judges it), and the rows kept are
/// numbered among themselves again.
///
/// ## Errors
///
/// Without `recover`, the first row the grammar refuses, as
/// [`normalize_plan_at`] reports it.
///
/// [`RenderedRow`]: darkmatter::markdown::lists::RenderedRow
pub fn plan_rendered_rows(
    rows: &[darkmatter::markdown::lists::RenderedRow],
    source: SequenceSource,
    declaring_path: &Path,
    document_fail_fast: bool,
    list_property: &str,
    sequence_id: String,
    recover: bool,
) -> Result<RecoveredPlan, CompositionError> {
    use darkmatter::markdown::lists::{GENERATED_KEYS, RowMetadata};
    let strictness = source.strictness();
    let mut parsed = Vec::with_capacity(rows.len());
    let mut generated = Vec::with_capacity(rows.len());
    let mut ordinals = Vec::with_capacity(rows.len());
    let mut failures = Vec::new();
    for row in rows {
        let ordinal = row.ordinal();
        let mut state = row.value().clone();
        let fields: Vec<Option<Value>> = GENERATED_KEYS.iter().map(|key| state.remove(*key)).collect();
        let property = format!("{list_property}[{ordinal}]");
        match parse_item(ordinal, &Value::Object(state), strictness, declaring_path, &property, !recover) {
            Ok(step) => {
                parsed.push(step);
                generated.push(fields);
                ordinals.push(ordinal);
            }
            Err(error) if recover => failures.push(ItemFailure { index: ordinal, error }),
            Err(error) => return Err(error),
        }
    }
    let rendered = |fields: &[Option<Value>]| -> Option<RowMetadata> {
        let [id, index, count, is_first, is_last] = fields else { return None };
        Some(RowMetadata {
            id: id.as_ref()?.as_str()?.to_string(),
            index: usize::try_from(index.as_ref()?.as_u64()?).ok()?,
            count: usize::try_from(count.as_ref()?.as_u64()?).ok()?,
            is_first: is_first.as_ref()?.as_bool()?,
            is_last: is_last.as_ref()?.as_bool()?,
        })
    };
    // A row set aside changes every kept row's position, so the kept rows
    // are numbered again, as a recovering read of authored items numbers
    // them.
    let metadata = match generated.iter().map(|fields| rendered(fields)).collect::<Option<Vec<_>>>() {
        Some(metadata) if failures.is_empty() => metadata,
        _ => darkmatter::markdown::lists::allocate_row_metadata(parsed.iter().map(|p| p.name.as_str())),
    };
    let plan = assemble_plan_with(parsed, metadata, source, sequence_id, document_fail_fast);
    Ok(RecoveredPlan { plan, ordinals, failures })
}

/// Parse a single authored item into its name, executable, and state portion.
fn parse_item(
    index: usize,
    item: &Value,
    strictness: Strictness,
    origin: &Path,
    property: &str,
    descend: bool,
) -> Result<ParsedStep, CompositionError> {
    match item {
        Value::String(s) => Ok(ParsedStep {
            name: s.clone(),
            raw_state: item.clone(),
            extra: Map::new(),
            executable: None,
        }),
        Value::Object(map) => parse_object_step(index, map, item, strictness, origin, property, descend),
        // `null` is a typed error under both contracts: leniency coerces a
        // value that *is* something into a name, it does not invent one.
        Value::Null => Err(CompositionError::SequenceNullItem { index, site: Box::new(SequenceSite::at(origin, property)) }),
        Value::Number(_) | Value::Bool(_) if strictness == Strictness::Lenient => {
            let name = scalar_name(item);
            Ok(ParsedStep {
                name: name.clone(),
                raw_state: Value::String(name),
                extra: Map::new(),
                executable: None,
            })
        }
        other => Err(CompositionError::sequence_invalid(
            crate::composition::error::Fault::of(crate::composition::error::SequenceRule::StepType).item(index + 1).actual_type(json_type_name(other)),
            format!("step {} must be a string or object, got {}", index + 1, json_type_name(other)),
            SequenceSite::at(origin, property),
        )),
    }
}

/// Render a scalar as its string name. Only reached under
/// [`Strictness::Lenient`], where `[1, 2, 3]` is a valid foreign-data list.
fn scalar_name(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Parse an object step: extract `name`, the (at most one) executable, its task
/// options, and the arbitrary state keys — rejecting reserved-key collisions.
fn parse_object_step(
    index: usize,
    map: &Map<String, Value>,
    raw: &Value,
    strictness: Strictness,
    origin: &Path,
    property: &str,
    descend: bool,
) -> Result<ParsedStep, CompositionError> {
    if descend {
        super::grammar::validate_task_grammar(map, origin, property)?;
    } else {
        super::grammar::validate_task_grammar_shallow(map, origin, property)?;
    }
    let name = match map.get("name") {
        Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
        // Foreign data may carry a non-string `name` (a numeric id, say); a
        // list authored for sequences may not.
        Some(other) if strictness == Strictness::Lenient && !other.is_null() => {
            scalar_name(other)
        }
        Some(other) => {
            return Err(CompositionError::SequenceStepNameWrongType {
                index,
                found: json_type_name(other).to_string(),
                site: Box::new(SequenceSite::at(origin, &format!("{property}.name"))),
            });
        }
        // A nameless foreign object gets its one-based ordinal, which then
        // dasherizes into an id exactly as an authored name would.
        None if strictness == Strictness::Lenient => (index + 1).to_string(),
        None => {
            return Err(CompositionError::SequenceStepNameMissing { index, site: Box::new(SequenceSite::at(origin, property)) });
        }
    };

    // Exactly-one executable field.
    let executable_keys: Vec<&str> = map
        .keys()
        .map(String::as_str)
        .filter(|k| reserved::is_executable_key(k))
        .collect();
    if executable_keys.len() > 1 {
        return Err(CompositionError::SequenceExclusiveExecutable {
            index,
            fields: executable_keys.iter().map(|s| (*s).to_string()).collect(),
            site: Box::new(SequenceSite::at(origin, property).in_task(name.clone())),
        });
    }
    let executable_field = executable_keys
        .first()
        .and_then(|k| ExecutableField::from_key(k));

    // Partition the remaining keys into task options and arbitrary state.
    let mut options = Map::new();
    let mut extra = Map::new();
    for (key, value) in map {
        if key == "name" || reserved::is_executable_key(key) {
            continue;
        }
        if reserved::is_task_option_key(key) {
            options.insert(key.clone(), value.clone());
        } else if reserved::is_reserved_state_key(key) {
            return Err(CompositionError::SequenceReservedStateKey {
                index,
                key: key.clone(),
                site: Box::new(SequenceSite::at(origin, &format!("{property}.{key}")).in_task(name.clone())),
            });
        } else {
            extra.insert(key.clone(), value.clone());
        }
    }

    // The task grammar already refused every option the executable and its
    // authored form do not take.
    let executable = executable_field.map(|field| StepExecutable {
        field,
        value: map.get(field.key()).cloned().unwrap_or(Value::Null),
        options,
    });

    Ok(ParsedStep {
        name,
        raw_state: raw.clone(),
        extra,
        executable,
    })
}

/// Allocate an invocation token for the sequence `source_path` before its
/// plan exists, so its root `initialize` and its plan share one `seq.run_id`
/// ([`SequencePlan::with_sequence_id`]).
#[must_use]
pub fn allocate_sequence_id(source_path: &Path) -> String {
    generate_sequence_id(source_path, &[])
}

/// Generate the lowercase xxHash invocation token from a canonical payload:
/// the resolved source path, the ordered state ids, a high-resolution UTC
/// timestamp, the process id, and the process-local monotonic counter.
///
/// The token is collision-resistant for correlation and logging; it is **not**
/// a uniqueness or security guarantee (xxHash is non-cryptographic).
fn generate_sequence_id(source_path: &Path, ids: &[String]) -> String {
    let counter = INVOCATION_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();

    let mut payload: Vec<u8> = Vec::new();
    payload.extend_from_slice(source_path.as_os_str().as_encoded_bytes());
    payload.push(0);
    for id in ids {
        payload.extend_from_slice(id.as_bytes());
        payload.push(0);
    }
    payload.extend_from_slice(&nanos.to_le_bytes());
    payload.extend_from_slice(&pid.to_le_bytes());
    payload.extend_from_slice(&counter.to_le_bytes());

    format!("{:016x}", biscuit_hash::xx_hash_bytes(&payload))
}
