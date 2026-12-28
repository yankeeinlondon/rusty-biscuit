//! Ports of `schema.py::{validate_receipt, receipt_cell_problems,
//! validate_observation, validate_collection}` over lossless [`Json`].
//!
//! Each problem's `message` is the exact Python problem string, `repr`
//! renderings included, and its `code` is the text before the first `:`; the
//! pointer is this port's addition. Every early return of the Python is
//! kept, so a document never yields more problems here than there. Where the
//! Python raises instead of reporting (a non-numeric count part, an
//! unhashable value used as a dictionary key), this port reports a located
//! problem or skips the check that would raise; `evidence-client/docs/contracts.md`
//! lists each case.

use std::collections::HashMap;

use crate::canonical::python::{
    PyNumber, add_decimal, hash_key, head, is_blank, repr, repr_list, str_of, truthy,
};
use crate::canonical::{
    Json, Object, Problem, canonical, child_pointer, identity, index_pointer, observation_canonical,
};

pub const COLLECTION_SCHEMA_VERSION: u64 = 3;
pub const RECEIPT_SCHEMA_VERSION: u64 = 2;
/// A version-1 receipt is legacy evidence with no adapter.
pub const LEGACY_RECEIPT_SCHEMA_VERSION: u64 = 1;
/// `schema.COLLECTION_SIZE_LIMIT`: an original collection's canonical bytes
/// never exceed this.
pub const COLLECTION_SIZE_LIMIT: usize = 256 * 1024;

pub const ENVIRONMENTS: &[&str] = &[
    "ubuntu-latest",
    "windows-latest",
    "macos-latest",
    "wsl2-ubuntu",
];
pub const GATES: &[&str] = &["lint", "check", "L1", "L2", "browser"];
/// `schema.BUILD_GATES`: the tiers a nextest filter can narrow.
pub const BUILD_GATES: &[&str] = &["L1", "L2", "browser"];
/// `schema.FILTER_KINDS`: why a cell ran part of its tier.
pub const FILTER_KINDS: &[&str] = &["test-input", "test-code"];
pub const COMPLETIONS: &[&str] = &["complete", "interrupted", "partial"];
pub const OUTCOMES: &[&str] = &["pass", "fail"];
pub const PRODUCER_KINDS: &[&str] = &["hook", "rig", "hosted", "seed"];
/// The optional receipt-cell field naming a mixed cell's nextest reports,
/// whose `report` is its maintenance case results. The adapter cites each
/// beside `report` and leaves the field out of the observation's cell, so a
/// local mixed observation has a hosted one's shape.
pub const CARGO_REPORTS: &str = "cargo_reports";
/// Where an observation's report bytes originally lived.
pub const REPORT_STORES: &[&str] = &["host-dir", "artifact"];
pub const FAILURE_DETAIL_LIMIT: usize = 20;

type Fields = &'static [(&'static str, bool)];

const RECEIPT_FIELDS: Fields = &[
    ("schema_version", true),
    ("environment", true),
    ("base", true),
    ("head", true),
    ("tree", true),
    ("scope_identity", true),
    ("completion", true),
    ("host", true),
    ("cells", true),
];
const RECEIPT_CELL_FIELDS: Fields = &[
    ("package", true),
    ("gate", true),
    ("outcome", true),
    ("exit_code", true),
    ("completion", true),
    ("counts", true),
    ("duration_s", true),
    ("gate_input_identity", true),
    ("backends", true),
    ("report", true),
    ("failed_tests", false),
    ("failure_detail_truncated", false),
    ("build", false),
    ("test_filter", false),
    ("filter_kind", false),
];
const RECEIPT_BUILD_FIELDS: Fields = &[("key", true), ("digest", true)];
const HOST_FIELDS: Fields = &[("os", true), ("kernel", true), ("report_dir", true)];
const COLLECTION_FIELDS: Fields = &[
    ("schema_version", true),
    ("environment", true),
    ("head", true),
    ("tree", true),
    ("observations", true),
];
const OBSERVATION_FIELDS: Fields = &[
    ("observation_id", true),
    ("retry_of", false),
    ("producer", true),
    ("base", true),
    ("scope_identity", true),
    ("completion", true),
    ("cell", true),
    ("proof", false),
    ("reports", true),
    ("features", false),
];
const OBSERVATION_HOST_FIELDS: Fields = &[
    ("os", true),
    ("kernel", true),
    ("label", false),
    ("report_dir", false),
];
const OBSERVATION_PRODUCER_FIELDS: Fields = &[
    ("kind", true),
    ("host", true),
    ("workflow", false),
    ("run_id", false),
    ("attempt", false),
    ("seed_id", false),
];
const OBSERVATION_PROOF_FIELDS: Fields = &[
    ("nextest_version", true),
    ("target", true),
    ("expected_listing_digest", true),
    ("completion_record_digest", false),
];
/// A companion-only cell's proof: its case listing and completion record,
/// with none of the Cargo provenance (`nextest_version`, `target`) a Rust
/// proof carries together.
const CASE_ONLY_PROOF_FIELDS: Fields = &[
    ("expected_listing_digest", true),
    ("completion_record_digest", false),
];

/// Whether `proof` takes the case-only shape: no `nextest_version` or
/// `target`, and a listing digest. Any other proof is judged as a Rust proof,
/// so every historically reported problem is unchanged.
fn is_case_only_proof(proof: &Json) -> bool {
    proof.as_object().is_some_and(|proof| {
        !proof.contains("nextest_version") && !proof.contains("target") && proof.contains("expected_listing_digest")
    })
}

const OBSERVATION_REPORT_FIELDS: Fields = &[
    ("path", true),
    ("sha256", true),
    ("bytes", true),
    ("store", true),
];
const COUNT_FIELDS: &[&str] = &["total", "passed", "failed", "skipped", "errored"];
const COUNT_PARTS: &[&str] = &["passed", "failed", "skipped", "errored"];

/// `_SHA`: a full 40-hex Git object ID.
pub(crate) fn is_git_sha(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(is_lower_hex)
}

/// `_IDENTITY`: 8 to 64 lowercase hex digits.
pub(crate) fn is_identity(text: &str) -> bool {
    (8..=64).contains(&text.len()) && text.bytes().all(is_lower_hex)
}

/// A strict SHA-256 hex digest.
pub(crate) fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(is_lower_hex)
}

fn is_lower_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
}

/// `schema.is_version`: an integer token equal to `expected`, never a
/// boolean or a float.
pub(crate) fn is_version(value: Option<&Json>, expected: u64) -> bool {
    value
        .and_then(Json::as_number)
        .and_then(|number| number.integer_text())
        == Some(&*expected.to_string())
}

fn exact_int(value: Option<&Json>) -> bool {
    value
        .and_then(Json::as_number)
        .is_some_and(|number| number.is_integer())
}

fn string_in(value: Option<&Json>, allowed: &[&str]) -> bool {
    value
        .and_then(Json::as_str)
        .is_some_and(|text| allowed.contains(&text))
}

/// `_keys`: object shape, required fields, then unknown fields in code-point
/// order. `code` is the problem code (`malformed-receipt` for evidence).
pub(crate) fn keys(
    where_: &str,
    value: Option<&Json>,
    fields: Fields,
    pointer: &str,
    code: &str,
) -> Vec<Problem> {
    let Some(object) = value.and_then(Json::as_object) else {
        return vec![Problem::coded(
            pointer,
            format!("{code}: {where_} must be an object"),
        )];
    };
    let mut problems: Vec<Problem> = fields
        .iter()
        .filter(|(name, required)| *required && !object.contains(name))
        .map(|(name, _)| {
            Problem::coded(
                &child_pointer(pointer, name),
                format!("{code}: {where_} is missing required field '{name}'"),
            )
        })
        .collect();
    for (name, _) in object.sorted() {
        if !fields.iter().any(|(known, _)| name == known) {
            let name = name.to_string_lossy();
            problems.push(Problem::coded(
                &child_pointer(pointer, &name),
                format!("{code}: {where_} has unknown field '{name}'"),
            ));
        }
    }
    problems
}

/// `_member`.
pub(crate) fn member(
    where_: &str,
    value: Option<&Json>,
    allowed: &[&str],
    code: &str,
    pointer: &str,
) -> Vec<Problem> {
    if string_in(value, allowed) {
        return Vec::new();
    }
    vec![Problem::coded(
        pointer,
        format!(
            "{code}: {where_} is {}, expected one of {}",
            repr(value),
            repr_list(allowed)
        ),
    )]
}

/// `_sha`.
pub(crate) fn sha(where_: &str, value: Option<&Json>, pointer: &str) -> Vec<Problem> {
    if value.and_then(Json::as_str).is_some_and(is_git_sha) {
        return Vec::new();
    }
    vec![Problem::coded(
        pointer,
        format!(
            "malformed-receipt: {where_} is not a full Git object ID: {}",
            repr(value)
        ),
    )]
}

/// `_str_list` without `allowed`, located at the first non-string element
/// when the value is a list.
fn string_list(where_: &str, value: Option<&Json>, pointer: &str) -> Vec<Problem> {
    let message = format!("malformed-receipt: {where_} must be a list of strings");
    match value.and_then(Json::as_array) {
        Some(items) => match items
            .iter()
            .position(|item| !matches!(item, Json::String(_)))
        {
            None => Vec::new(),
            Some(bad) => vec![Problem::coded(&index_pointer(pointer, bad), message)],
        },
        None => vec![Problem::coded(pointer, message)],
    }
}

/// `_IDENTITY.fullmatch(str(value))`, the coercion that lets an integer of
/// 8+ decimal digits pass (a documented quirk).
fn identity_like(value: Option<&Json>) -> bool {
    is_identity(&str_of(value))
}

/// `_counts`.
fn counts(label: &str, value: Option<&Json>, pointer: &str) -> Vec<Problem> {
    let Some(object) = value.and_then(Json::as_object) else {
        return vec![Problem::coded(
            pointer,
            format!("malformed-receipt: {label} counts must be an object"),
        )];
    };
    let mut problems: Vec<Problem> = COUNT_FIELDS
        .iter()
        .filter(|field| !object.contains(field))
        .map(|field| {
            Problem::coded(
                &child_pointer(pointer, field),
                format!("malformed-receipt: {label} counts is missing '{field}'"),
            )
        })
        .collect();
    for field in COUNT_FIELDS {
        if let Some(PyNumber::Int(text)) = PyNumber::of(object.get(field))
            && text.starts_with('-')
        {
            problems.push(Problem::coded(
                &child_pointer(pointer, field),
                format!("malformed-receipt: {label} counts.{field} must be a non-negative integer"),
            ));
        }
    }
    if !problems.is_empty() {
        return problems;
    }

    let mut sum = PyNumber::Int("0".to_owned());
    for field in COUNT_PARTS {
        let at = child_pointer(pointer, field);
        let Some(part) = PyNumber::of(object.get(field)) else {
            // Python's `sum` raises TypeError here; a port must answer.
            problems.push(Problem::coded(
                &at,
                format!("malformed-receipt: {label} counts.{field} must be a number"),
            ));
            continue;
        };
        if !problems.is_empty() {
            continue;
        }
        sum = match (&sum, &part) {
            // Integer parts are non-negative here: a negative one returned above.
            (PyNumber::Int(left), PyNumber::Int(right)) => PyNumber::Int(add_decimal(left, right)),
            _ => match (sum.to_f64(), part.to_f64()) {
                (Some(left), Some(right)) => PyNumber::Float(left + right),
                _ => {
                    // Python raises OverflowError converting an int past the double range.
                    problems.push(Problem::coded(
                        &at,
                        format!("malformed-receipt: {label} counts.{field} is too large to sum with a float"),
                    ));
                    continue;
                }
            },
        };
    }
    if !problems.is_empty() {
        return problems;
    }
    let total = object.get("total");
    if !PyNumber::of(total).is_some_and(|total| sum.equals(&total)) {
        problems.push(Problem::coded(
            &child_pointer(pointer, "total"),
            format!(
                "malformed-receipt: {label} counts.total is {} but its parts sum to {}",
                str_of(total),
                sum.text()
            ),
        ));
    }
    problems
}

/// `receipt_cell_problems`. `environment` is the raw value the caller labels
/// with: the receipt's `environment`, or the collection's.
pub fn receipt_cell_problems(
    entry: Option<&Json>,
    environment: Option<&Json>,
    pointer: &str,
) -> Vec<Problem> {
    let mut problems = keys(
        "receipt cell",
        entry,
        RECEIPT_CELL_FIELDS,
        pointer,
        "malformed-receipt",
    );
    let Some(entry) = entry.and_then(Json::as_object) else {
        return problems;
    };
    let at = |name: &str| child_pointer(pointer, name);
    let package = entry
        .get("package")
        .and_then(Json::as_json_string)
        .filter(|text| !text.is_empty());
    let gate = entry.get("gate").and_then(Json::as_json_string);
    let (Some(package), Some(gate)) = (package, gate) else {
        let where_ = if package.is_none() {
            at("package")
        } else {
            at("gate")
        };
        problems.push(Problem::coded(
            &where_,
            "malformed-receipt: receipt cell names no package and gate".to_owned(),
        ));
        return problems;
    };
    let label = format!(
        "receipt cell {}/{}/{}",
        package.to_string_lossy(),
        str_of(environment),
        gate.to_string_lossy()
    );
    if let Some(filter) = entry.get("test_filter") {
        let narrowing = filter.as_json_string().is_some_and(|text| !is_blank(text));
        let test_code = entry.get("filter_kind").and_then(Json::as_str) == Some("test-code");
        let (gates, name, tiers): (&[&str], _, _) = if test_code {
            (BUILD_GATES, "test-code test_filter", "L1, L2 or browser")
        } else {
            (&["L1"], "test_filter", "L1")
        };
        if !narrowing || !gates.iter().any(|known| gate == *known) {
            problems.push(Problem::coded(
                &at("test_filter"),
                format!("malformed-receipt: {label} carries a {name}, which only a non-empty {tiers} narrowing may be"),
            ));
        }
    }
    if let Some(kind) = entry.get("filter_kind") {
        problems.extend(member(
            &format!("{label} filter_kind"),
            Some(kind),
            FILTER_KINDS,
            "malformed-receipt",
            &at("filter_kind"),
        ));
        if !entry.contains("test_filter") {
            problems.push(Problem::coded(
                &at("filter_kind"),
                format!("malformed-receipt: {label} carries filter_kind and no test_filter"),
            ));
        }
    }
    problems.extend(member(
        &format!("{label} gate"),
        entry.get("gate"),
        GATES,
        "unknown-gate",
        &at("gate"),
    ));
    problems.extend(member(
        &format!("{label} outcome"),
        entry.get("outcome"),
        OUTCOMES,
        "malformed-receipt",
        &at("outcome"),
    ));
    problems.extend(member(
        &format!("{label} completion"),
        entry.get("completion"),
        COMPLETIONS,
        "malformed-receipt",
        &at("completion"),
    ));
    problems.extend(counts(&label, entry.get("counts"), &at("counts")));
    if !identity_like(entry.get("gate_input_identity")) {
        problems.push(Problem::coded(
            &at("gate_input_identity"),
            format!("malformed-receipt: {label} has no gate-input identity"),
        ));
    }
    if !exact_int(entry.get("exit_code")) {
        problems.push(Problem::coded(
            &at("exit_code"),
            format!("malformed-receipt: {label} exit_code must be an integer"),
        ));
    }
    let duration = match entry.get("duration_s") {
        Some(Json::Bool(_)) => None,
        other => PyNumber::of(other),
    };
    if duration.is_none_or(|duration| duration.is_negative()) {
        problems.push(Problem::coded(
            &at("duration_s"),
            format!("malformed-receipt: {label} duration_s must be a non-negative number"),
        ));
    }
    if !matches!(entry.get("report"), Some(Json::String(_))) {
        problems.push(Problem::coded(
            &at("report"),
            format!("malformed-receipt: {label} report must be a string"),
        ));
    }
    problems.extend(string_list(
        &format!("{label} backends"),
        entry.get("backends"),
        &at("backends"),
    ));
    if let Some(build) = entry.get("build") {
        problems.extend(keys(
            &format!("{label} build"),
            Some(build),
            RECEIPT_BUILD_FIELDS,
            &at("build"),
            "malformed-receipt",
        ));
        if let Some(build) = build.as_object() {
            for field in ["key", "digest"] {
                if !identity_like(build.get(field)) {
                    problems.push(Problem::coded(
                        &child_pointer(&at("build"), field),
                        format!("malformed-receipt: {label} build {field} is not a digest"),
                    ));
                }
            }
        }
    }
    // `entry.get("failed_tests", [])`: absent reads as an empty list; present
    // `null` is checked as `None`.
    let empty = Json::Array(Vec::new());
    let failed = entry.get("failed_tests").unwrap_or(&empty);
    problems.extend(string_list(
        &format!("{label} failed_tests"),
        Some(failed),
        &at("failed_tests"),
    ));
    if let Some(items) = failed.as_array()
        && items.len() > FAILURE_DETAIL_LIMIT
    {
        problems.push(Problem::coded(
            &at("failed_tests"),
            format!(
                "malformed-receipt: {label} names {} failed tests, over the {FAILURE_DETAIL_LIMIT} the receipt carries; truncate and set failure_detail_truncated",
                items.len()
            ),
        ));
    }
    if entry.get("outcome").and_then(Json::as_str) == Some("fail")
        && entry.get("completion").and_then(Json::as_str) == Some("complete")
        && !truthy(Some(failed))
        && !truthy(entry.get("failure_detail_truncated"))
    {
        problems.push(Problem::coded(
            pointer,
            format!("malformed-receipt: {label} failed but names no failing test; a failure with no detail cannot be acted on"),
        ));
    }
    problems
}

/// `_cargo_reports_problems`: a receipt cell's optional [`CARGO_REPORTS`],
/// and the cell without it, which is the observation cell its adapter
/// writes and is checked as one.
fn cargo_reports_problems(entry: &Json, pointer: &str) -> (Vec<Problem>, Json) {
    let Some(object) = entry.as_object() else {
        return (Vec::new(), entry.clone());
    };
    let Some(reports) = object.get(CARGO_REPORTS) else {
        return (Vec::new(), entry.clone());
    };
    let well_formed = reports.as_array().is_some_and(|items| {
        !items.is_empty()
            && items.iter().all(|item| item.as_json_string().is_some_and(|path| !path.is_empty()))
            && items.iter().all(|item| Some(item) != object.get("report"))
    });
    let problems = if well_formed {
        Vec::new()
    } else {
        vec![Problem::coded(
            &child_pointer(pointer, CARGO_REPORTS),
            format!(
                "malformed-receipt: receipt cell {CARGO_REPORTS} must be a non-empty list of report paths other than its report"
            ),
        )]
    };
    (problems, Json::Object(object.without(CARGO_REPORTS)))
}

/// `validate_receipt`: every reason `document` is not a valid version-2
/// receipt.
pub fn validate_receipt(document: &Json) -> Vec<Problem> {
    let Some(receipt) = document
        .as_object()
        .filter(|object| object.contains("schema_version"))
    else {
        return keys(
            "receipt",
            Some(document),
            RECEIPT_FIELDS,
            "",
            "malformed-receipt",
        );
    };
    let version = receipt.get("schema_version");
    if is_version(version, LEGACY_RECEIPT_SCHEMA_VERSION) {
        return vec![Problem::coded(
            "/schema_version",
            "v1-requires-exact-tree: a version-1 receipt carries no per-cell outcome and is reusable only on exact tree identity, pass-only, whole-environment".to_owned(),
        )];
    }
    if !is_version(version, RECEIPT_SCHEMA_VERSION) {
        return vec![Problem::coded(
            "/schema_version",
            format!(
                "unknown-schema-version: receipt is version {}, this tool reads {RECEIPT_SCHEMA_VERSION} and {LEGACY_RECEIPT_SCHEMA_VERSION}",
                repr(version)
            ),
        )];
    }
    let mut problems = keys(
        "receipt",
        Some(document),
        RECEIPT_FIELDS,
        "",
        "malformed-receipt",
    );
    if !problems.is_empty() {
        return problems;
    }
    let environment = receipt.get("environment");
    problems.extend(member(
        "receipt environment",
        environment,
        ENVIRONMENTS,
        "unknown-environment",
        "/environment",
    ));
    for field in ["base", "head", "tree"] {
        problems.extend(sha(
            &format!("receipt {field}"),
            receipt.get(field),
            &format!("/{field}"),
        ));
    }
    if !identity_like(receipt.get("scope_identity")) {
        problems.push(Problem::coded(
            "/scope_identity",
            "malformed-receipt: receipt scope_identity is not a hex identity".to_owned(),
        ));
    }
    problems.extend(member(
        "receipt completion",
        receipt.get("completion"),
        COMPLETIONS,
        "malformed-receipt",
        "/completion",
    ));
    problems.extend(keys(
        "receipt host",
        receipt.get("host"),
        HOST_FIELDS,
        "/host",
        "malformed-receipt",
    ));

    let Some(cells) = receipt
        .get("cells")
        .and_then(Json::as_array)
        .filter(|cells| !cells.is_empty())
    else {
        problems.push(Problem::coded(
            "/cells",
            "malformed-receipt: receipt cells must be a non-empty list".to_owned(),
        ));
        return problems;
    };
    let mut seen: HashMap<(String, String), &Object> = HashMap::new();
    for (index, entry) in cells.iter().enumerate() {
        let pointer = index_pointer("/cells", index);
        let (entry_problems, cell) = cargo_reports_problems(entry, &pointer);
        problems.extend(entry_problems);
        problems.extend(receipt_cell_problems(Some(&cell), environment, &pointer));
        let Some(cell) = entry
            .as_object()
            .filter(|cell| cell.contains("package") && cell.contains("gate"))
        else {
            continue;
        };
        // An unhashable package or gate makes Python's `key in seen` raise;
        // the cell problems above already reject it, so it is skipped here.
        let (Some(package_key), Some(gate_key)) =
            (hash_key(cell.get("package")), hash_key(cell.get("gate")))
        else {
            continue;
        };
        match seen.get(&(package_key.clone(), gate_key.clone())) {
            Some(previous) => {
                if canonical(&Json::Object((*previous).clone())) != canonical(entry) {
                    let label = format!(
                        "receipt cell {}/{}/{}",
                        str_of(cell.get("package")),
                        str_of(environment),
                        str_of(cell.get("gate"))
                    );
                    problems.push(Problem::coded(
                        &pointer,
                        format!(
                            "conflicting-evidence: {label} appears twice with different results"
                        ),
                    ));
                }
            }
            None => {
                seen.insert((package_key, gate_key), cell);
            }
        }
    }
    problems
}

/// `validate_observation`, plus the observation's canonical text when its
/// `observation_id` is hex (computed for the identity check anyway).
pub(crate) fn observation_problems(
    observation: Option<&Json>,
    environment: Option<&Json>,
    pointer: &str,
) -> (Vec<Problem>, Option<String>) {
    let mut problems = keys(
        "observation",
        observation,
        OBSERVATION_FIELDS,
        pointer,
        "malformed-receipt",
    );
    let Some(observation) = observation
        .and_then(Json::as_object)
        .filter(|_| problems.is_empty())
    else {
        return (problems, None);
    };
    let at = |name: &str| child_pointer(pointer, name);
    let id = observation.get("observation_id");
    let label = format!("observation {}", head(&str_of(id), 12));
    let Some(id) = id.and_then(Json::as_str).filter(|id| is_identity(id)) else {
        return (
            vec![Problem::coded(
                &at("observation_id"),
                format!("malformed-receipt: {label} has no hex observation_id"),
            )],
            None,
        );
    };
    let (text, identity_text) = observation_canonical(observation);
    if id != identity(&identity_text) {
        problems.push(Problem::coded(
            &at("observation_id"),
            format!("observation-id-mismatch: {label} is not the identity of its own content"),
        ));
    }
    if let Some(retry) = observation.get("retry_of") {
        match retry.as_str().filter(|retry| is_identity(retry)) {
            None => problems.push(Problem::coded(
                &at("retry_of"),
                format!("observation-link-invalid: {label} retry_of must be an observation id"),
            )),
            Some(retry) if retry == id => {
                problems.push(Problem::coded(
                    &at("retry_of"),
                    format!("observation-link-invalid: {label} retries itself"),
                ));
            }
            Some(_) => {}
        }
    }
    problems.extend(sha(
        &format!("{label} base"),
        observation.get("base"),
        &at("base"),
    ));
    if !identity_like(observation.get("scope_identity")) {
        problems.push(Problem::coded(
            &at("scope_identity"),
            format!("malformed-receipt: {label} scope_identity is not a hex identity"),
        ));
    }
    problems.extend(member(
        &format!("{label} completion"),
        observation.get("completion"),
        COMPLETIONS,
        "malformed-receipt",
        &at("completion"),
    ));
    if observation
        .get("features")
        .is_some_and(|features| !matches!(features, Json::String(_)))
    {
        problems.push(Problem::coded(
            &at("features"),
            format!("malformed-receipt: {label} features must be a string"),
        ));
    }

    let producer = observation.get("producer");
    let producer_at = |name: &str| child_pointer(&at("producer"), name);
    problems.extend(keys(
        &format!("{label} producer"),
        producer,
        OBSERVATION_PRODUCER_FIELDS,
        &at("producer"),
        "malformed-receipt",
    ));
    let mut kind = None;
    let mut host = None;
    if let Some(producer) = producer.and_then(Json::as_object) {
        kind = producer.get("kind");
        host = producer.get("host");
        problems.extend(member(
            &format!("{label} producer kind"),
            kind,
            PRODUCER_KINDS,
            "malformed-receipt",
            &producer_at("kind"),
        ));
        problems.extend(keys(
            &format!("{label} producer host"),
            host,
            OBSERVATION_HOST_FIELDS,
            &producer_at("host"),
            "malformed-receipt",
        ));
        if let Some(host) = host.and_then(Json::as_object) {
            let host_at = |name: &str| child_pointer(&producer_at("host"), name);
            for field in ["os", "kernel"] {
                if !host
                    .get(field)
                    .and_then(Json::as_json_string)
                    .is_some_and(|text| !text.is_empty())
                {
                    problems.push(Problem::coded(
                        &host_at(field),
                        format!("malformed-receipt: {label} host {field} must be a string"),
                    ));
                }
            }
            for field in ["label", "report_dir"] {
                if host
                    .get(field)
                    .is_some_and(|value| !matches!(value, Json::String(_)))
                {
                    problems.push(Problem::coded(
                        &host_at(field),
                        format!("malformed-receipt: {label} host {field} must be a string"),
                    ));
                }
            }
        }
        // Python looks `kind` up in a dict, which raises for an unhashable
        // list or object; such a kind is already reported and requires nothing.
        let required: &[&str] = match kind.and_then(Json::as_str) {
            Some("hosted") => &["workflow", "run_id", "attempt"],
            Some("seed") => &["seed_id"],
            _ => &[],
        };
        for name in required {
            if !producer.contains(name) {
                problems.push(Problem::coded(
                    &producer_at(name),
                    format!(
                        "malformed-receipt: {label} producer {} needs '{name}'",
                        str_of(kind)
                    ),
                ));
            }
        }
        for name in ["workflow", "run_id", "seed_id"] {
            if producer
                .get(name)
                .is_some_and(|value| !matches!(value, Json::String(_)))
            {
                problems.push(Problem::coded(
                    &producer_at(name),
                    format!("malformed-receipt: {label} producer {name} must be a string"),
                ));
            }
        }
        if let Some(attempt) = producer.get("attempt") {
            let positive = attempt
                .as_number()
                .and_then(|number| number.integer_text())
                .is_some_and(|text| !text.starts_with('-') && text != "0");
            if !positive {
                problems.push(Problem::coded(
                    &producer_at("attempt"),
                    format!(
                        "malformed-receipt: {label} producer attempt must be a positive integer"
                    ),
                ));
            }
        }
    }

    let cell = observation.get("cell");
    let cell_outcome = cell
        .and_then(Json::as_object)
        .and_then(|cell| cell.get("outcome"))
        .and_then(Json::as_str);
    if kind.and_then(Json::as_str) == Some("hook") {
        if observation.contains("proof") {
            problems.push(Problem::coded(
                &at("proof"),
                format!("malformed-receipt: {label} is a hook observation, which proves through its report counts and carries no proof"),
            ));
        }
    } else if let Some(proof) = observation.get("proof") {
        problems.extend(keys(
            &format!("{label} proof"),
            Some(proof),
            if is_case_only_proof(proof) { CASE_ONLY_PROOF_FIELDS } else { OBSERVATION_PROOF_FIELDS },
            &at("proof"),
            "malformed-receipt",
        ));
        if let Some(proof) = proof.as_object() {
            for (name, _) in OBSERVATION_PROOF_FIELDS {
                if proof
                    .get(name)
                    .is_some_and(|value| value.as_json_string().is_none_or(|text| text.is_empty()))
                {
                    problems.push(Problem::coded(
                        &child_pointer(&at("proof"), name),
                        format!(
                            "malformed-receipt: {label} proof {name} must be a non-empty string"
                        ),
                    ));
                }
            }
            if cell_outcome == Some("pass") && !proof.contains("completion_record_digest") {
                problems.push(Problem::coded(
                    &child_pointer(&at("proof"), "completion_record_digest"),
                    format!("observation-proof-missing: {label} passed and its proof cites no completion record"),
                ));
            }
        }
    } else if cell_outcome != Some("fail") {
        problems.push(Problem::coded(
            &at("proof"),
            format!(
                "observation-proof-missing: {label} is a {} observation and names no proof",
                repr(kind)
            ),
        ));
    }

    problems.extend(receipt_cell_problems(cell, environment, &at("cell")));

    let Some(reports) = observation.get("reports").and_then(Json::as_array) else {
        problems.push(Problem::coded(
            &at("reports"),
            format!("malformed-receipt: {label} reports must be a list"),
        ));
        return (problems, Some(text));
    };
    for (index, report) in reports.iter().enumerate() {
        let report_pointer = index_pointer(&at("reports"), index);
        let report_at = |name: &str| child_pointer(&report_pointer, name);
        problems.extend(keys(
            &format!("{label} report"),
            Some(report),
            OBSERVATION_REPORT_FIELDS,
            &report_pointer,
            "malformed-receipt",
        ));
        let Some(report) = report.as_object() else {
            continue;
        };
        if !report
            .get("path")
            .and_then(Json::as_json_string)
            .is_some_and(|path| !path.is_empty())
        {
            problems.push(Problem::coded(
                &report_at("path"),
                format!("malformed-receipt: {label} report path must be a string"),
            ));
        }
        if !report
            .get("sha256")
            .and_then(Json::as_str)
            .is_some_and(is_sha256)
        {
            problems.push(Problem::coded(
                &report_at("sha256"),
                format!("malformed-receipt: {label} report sha256 is not a digest"),
            ));
        }
        let count = report
            .get("bytes")
            .and_then(Json::as_number)
            .and_then(|number| number.integer_text());
        if !count.is_some_and(|text| !text.starts_with('-')) {
            problems.push(Problem::coded(
                &report_at("bytes"),
                format!("malformed-receipt: {label} report bytes must be a count"),
            ));
        }
        let store = report.get("store");
        problems.extend(member(
            &format!("{label} report store"),
            store,
            REPORT_STORES,
            "malformed-receipt",
            &report_at("store"),
        ));
        if store.and_then(Json::as_str) == Some("host-dir")
            && let Some(host) = host.and_then(Json::as_object)
            && !truthy(host.get("report_dir"))
        {
            problems.push(Problem::coded(
                &child_pointer(&producer_at("host"), "report_dir"),
                format!("malformed-receipt: {label} cites a host-dir report and its host names no report_dir"),
            ));
        }
    }
    if let Some(cell) = cell.and_then(Json::as_object)
        && cell.get("completion").and_then(Json::as_str) == Some("complete")
        && let Some(named) = cell.get("report").and_then(Json::as_json_string)
    {
        let cited = reports.iter().any(|report| {
            report
                .as_object()
                .and_then(|report| report.get("path"))
                .and_then(Json::as_json_string)
                == Some(named)
        });
        if !cited {
            problems.push(Problem::coded(
                &child_pointer(&at("cell"), "report"),
                format!(
                    "observation-report-unavailable: {label} is complete and names report {}, which none of its references cite",
                    crate::canonical::python::repr_string(named)
                ),
            ));
        }
    }
    (problems, Some(text))
}

/// `validate_observation`: every reason `observation` is not a valid
/// collection member. `environment` labels messages only.
pub fn validate_observation(observation: &Json, environment: &Json, pointer: &str) -> Vec<Problem> {
    observation_problems(Some(observation), Some(environment), pointer).0
}

/// A cell's identity for retry purposes: `(package, gate, test_filter,
/// filter_kind)`, a cell without a filter being the unfiltered cell and a
/// filter without a kind a `test-input` one.
fn retry_cell_key(observation: &Object) -> String {
    let cell = observation.get("cell").and_then(Json::as_object);
    let field = |name: &str| {
        cell.and_then(|cell| cell.get(name))
            .map(canonical)
            .unwrap_or_else(|| "\"\"".to_owned())
    };
    let kind = cell
        .filter(|cell| cell.contains("test_filter"))
        .map(|cell| cell.get("filter_kind").map_or("\"test-input\"".to_owned(), canonical))
        .unwrap_or_default();
    format!(
        "{}\u{0}{}\u{0}{}\u{0}{kind}",
        field("package"),
        field("gate"),
        field("test_filter")
    )
}

/// `validate_collection`: every reason `document` is not a valid version-3
/// collection.
pub fn validate_collection(document: &Json) -> Vec<Problem> {
    collection_problems(document).0
}

/// `validate_collection`, plus each observation's canonical text in
/// collection order when no problem is found.
pub(crate) fn collection_problems(document: &Json) -> (Vec<Problem>, Vec<String>) {
    let Some(collection) = document
        .as_object()
        .filter(|object| object.contains("schema_version"))
    else {
        return (
            keys(
                "observation collection",
                Some(document),
                COLLECTION_FIELDS,
                "",
                "malformed-receipt",
            ),
            Vec::new(),
        );
    };
    let version = collection.get("schema_version");
    if !is_version(version, COLLECTION_SCHEMA_VERSION) {
        return (
            vec![Problem::coded(
                "/schema_version",
                format!(
                    "unknown-schema-version: collection is version {}, this tool reads {COLLECTION_SCHEMA_VERSION}",
                    repr(version)
                ),
            )],
            Vec::new(),
        );
    }
    let mut problems = keys(
        "observation collection",
        Some(document),
        COLLECTION_FIELDS,
        "",
        "malformed-receipt",
    );
    if !problems.is_empty() {
        return (problems, Vec::new());
    }
    problems.extend(member(
        "collection environment",
        collection.get("environment"),
        ENVIRONMENTS,
        "unknown-environment",
        "/environment",
    ));
    for field in ["head", "tree"] {
        problems.extend(sha(
            &format!("collection {field}"),
            collection.get(field),
            &format!("/{field}"),
        ));
    }
    let Some(observations) = collection.get("observations").and_then(Json::as_array) else {
        problems.push(Problem::coded(
            "/observations",
            "malformed-receipt: collection observations must be a list".to_owned(),
        ));
        return (problems, Vec::new());
    };
    // `str(environment)`: a string labels as itself; anything else as its repr.
    let environment = Json::string(&str_of(collection.get("environment")));
    // Python's `ids[id] = observation` keeps the first insertion position and
    // the last value.
    let mut order: Vec<&str> = Vec::new();
    let mut ids: HashMap<&str, (&Object, String)> = HashMap::new();
    let mut texts = Vec::with_capacity(observations.len());
    for (index, observation) in observations.iter().enumerate() {
        let pointer = index_pointer("/observations", index);
        let (found, text) = observation_problems(Some(observation), Some(&environment), &pointer);
        texts.push(text.unwrap_or_default());
        let clean = found.is_empty();
        problems.extend(found);
        let Some(object) = observation.as_object().filter(|_| clean) else {
            continue;
        };
        let Some(id) = object.get("observation_id").and_then(Json::as_str) else {
            continue;
        };
        if ids.contains_key(id) {
            problems.push(Problem::coded(
                &child_pointer(&pointer, "observation_id"),
                format!(
                    "conflicting-evidence: observation {} appears twice",
                    head(id, 12)
                ),
            ));
        } else {
            order.push(id);
        }
        ids.insert(id, (object, pointer));
    }
    if !problems.is_empty() {
        return (problems, Vec::new());
    }

    let listed: Vec<&str> = observations
        .iter()
        .filter_map(|observation| observation.as_object()?.get("observation_id")?.as_str())
        .collect();
    let mut sorted: Vec<&str> = ids.keys().copied().collect();
    sorted.sort_unstable();
    if listed != sorted {
        problems.push(Problem::coded(
            "/observations",
            "malformed-receipt: collection observations are not sorted by id".to_owned(),
        ));
    }
    for id in &order {
        let (observation, pointer) = &ids[id];
        let Some(target) = observation.get("retry_of").and_then(Json::as_str) else {
            continue;
        };
        let label = format!("observation {}", head(id, 12));
        let at = child_pointer(pointer, "retry_of");
        let Some((previous, _)) = ids.get(target) else {
            problems.push(Problem::coded(
                &at,
                format!(
                    "observation-link-invalid: {label} retries {}, which is absent",
                    head(target, 12)
                ),
            ));
            continue;
        };
        if retry_cell_key(previous) != retry_cell_key(observation) {
            problems.push(Problem::coded(
                &at,
                format!("observation-link-invalid: {label} retries an observation of another cell"),
            ));
        }
        let mut visited = vec![*id];
        let mut cursor = Some(target);
        while let Some(current) = cursor {
            if visited.contains(&current) {
                problems.push(Problem::coded(
                    &at,
                    format!("observation-link-invalid: {label} is on a retry cycle"),
                ));
                break;
            }
            visited.push(current);
            cursor = ids
                .get(current)
                .and_then(|(next, _)| next.get("retry_of"))
                .and_then(Json::as_str);
        }
    }
    if problems.is_empty() {
        (problems, texts)
    } else {
        (problems, Vec::new())
    }
}
