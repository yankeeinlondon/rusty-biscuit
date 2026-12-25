//! The approved exact-skip budget, `.github/ci/ci-baseline.toml`, as the plan
//! snapshots it.
//!
//! Ported from the retired Python planner: `load_skip_policy` and
//! `applicable_skip_entries`.

use std::collections::BTreeSet;

use evidence_client::plan_contract::PolicyDate;

use super::pyfmt::{toml_equals_int, toml_error, toml_repr, toml_str, toml_truthy, toml_type};
use super::validate_expiry;
use crate::doc::{Json, Object, ObjectExt};
use crate::error::{PlanError, Result};
use crate::host::Workspace;
use crate::tables::{BASELINE_POLICY_PATH, BASELINE_SCHEMA_VERSION, ENVIRONMENTS};

/// `schema.GATES`: the plan's gate vocabulary, which a baseline `tier` names.
/// Not `tables::GATES`, which is the gate-input policy's narrower set.
const PLAN_GATES: &[&str] = &["lint", "check", "L1", "L2", "browser"];

const GOVERNANCE_FIELDS: &[&str] = &["package", "environment", "tier", "owner", "reason", "source_run"];

/// The snapshot of the baseline a plan carries (`load_skip_policy`):
/// `{source, content_hash, entries}`.
///
/// An absent file and a zero-byte one are the same empty policy, and both
/// hash the empty string. `content_hash` is the planned build key of the
/// file's text, so a comment-only edit changes it. Each entry spells the
/// file's `tier` as the plan's `gate`; `tests`, `backend`, and `expiry` are
/// carried only when present (`backend` and `expiry` only when non-empty).
/// The parse is strict TOML: duplicate keys, a redefined table, or trailing
/// content are refused, and a TOML date is read as its `YYYY-MM-DD` text.
///
/// # Errors
///
/// A runtime error for unparseable TOML, another `schema_version`, an entry
/// missing its governance or naming an unknown environment or tier, or an
/// entry whose expiry is before `today`.
pub fn load_skip_policy(workspace: &dyn Workspace, today: PolicyDate) -> Result<Object> {
    // The documented contract: a missing baseline is the empty policy.
    let content = workspace.read(BASELINE_POLICY_PATH)?.unwrap_or_default();
    let unparseable = |detail: String| PlanError::runtime(format!("{BASELINE_POLICY_PATH}: cannot be parsed: {detail}"));
    let text = std::str::from_utf8(&content).map_err(|error| {
        let position = error.valid_up_to();
        unparseable(format!(
            "'utf-8' codec can't decode byte 0x{:02x} in position {position}",
            content[position]
        ))
    })?;
    let document: toml::Table = if text.is_empty() {
        toml::Table::new()
    } else {
        toml::from_str(text).map_err(|error| unparseable(toml_error(&error, text)))?
    };
    if !document.is_empty() && !toml_equals_int(document.get("schema_version"), BASELINE_SCHEMA_VERSION as i64) {
        let found = document.get("schema_version").map_or_else(|| "None".to_owned(), toml_repr);
        return Err(PlanError::runtime(format!(
            "{BASELINE_POLICY_PATH}: schema_version must be {BASELINE_SCHEMA_VERSION}, got {found}"
        )));
    }

    let mut entries = Vec::new();
    for (index, item) in skip_items(document.get("skip"))?.into_iter().enumerate() {
        let label = format!("{BASELINE_POLICY_PATH} [[skip]] #{index}");
        let Some(entry) = item.as_table() else {
            return Err(PlanError::runtime(format!("{label}: must be a table")));
        };
        let missing: Vec<&str> = GOVERNANCE_FIELDS
            .iter()
            .copied()
            .filter(|field| !entry.get(*field).is_some_and(toml_truthy))
            .collect();
        if !missing.is_empty() {
            return Err(PlanError::runtime(format!("{label}: missing {}", missing.join(", "))));
        }
        let environment = &entry["environment"];
        if !environment.as_str().is_some_and(|name| ENVIRONMENTS.contains(&name)) {
            return Err(PlanError::runtime(format!(
                "{label}: names environment {}, which is not one of {}",
                toml_repr(environment),
                super::pyfmt::repr_list(ENVIRONMENTS)
            )));
        }
        let tier = &entry["tier"];
        if !tier.as_str().is_some_and(|name| PLAN_GATES.contains(&name)) {
            return Err(PlanError::runtime(format!(
                "{label}: names tier {}, which is not one of {}",
                toml_repr(tier),
                super::pyfmt::repr_list(PLAN_GATES)
            )));
        }
        if let Some(expiry) = entry.get("expiry") {
            validate_expiry(&label, "expiry", &Json::string(&toml_str(expiry)), today)?;
        }
        let mut record = Object::new();
        record.insert("package", toml_str(&entry["package"]));
        record.insert("environment", toml_str(environment));
        record.insert("gate", toml_str(tier));
        record.insert("owner", toml_str(&entry["owner"]));
        record.insert("reason", toml_str(&entry["reason"]));
        record.insert("source_run", toml_str(&entry["source_run"]));
        if let Some(tests) = entry.get("tests") {
            record.insert("tests", crate::doc::strings(iterated(tests)?));
        }
        if let Some(backend) = entry.get("backend").filter(|value| toml_truthy(value)) {
            record.insert("backend", toml_str(backend));
        }
        if let Some(expiry) = entry.get("expiry").filter(|value| toml_truthy(value)) {
            record.insert("expiry", toml_str(expiry));
        }
        entries.push(Json::Object(record));
    }

    let mut policy = Object::new();
    policy.insert("source", BASELINE_POLICY_PATH);
    policy.insert(
        "content_hash",
        biscuit_hash::planned_build_key(&String::from_utf8_lossy(&content)),
    );
    policy.insert("entries", Json::Array(entries));
    Ok(policy)
}

/// What `for entry in document.get("skip", [])` visits: an array's items, a
/// table's keys, a string's characters.
fn skip_items(skip: Option<&toml::Value>) -> Result<Vec<toml::Value>> {
    Ok(match skip {
        None => Vec::new(),
        Some(toml::Value::Array(items)) => items.clone(),
        Some(other) => iterated(other)?.into_iter().map(toml::Value::String).collect(),
    })
}

/// `[str(item) for item in value]` for a `tomllib` value.
fn iterated(value: &toml::Value) -> Result<Vec<String>> {
    match value {
        toml::Value::Array(items) => Ok(items.iter().map(toml_str).collect()),
        toml::Value::Table(table) => Ok(table.keys().cloned().collect()),
        toml::Value::String(text) => Ok(text.chars().map(String::from).collect()),
        other => Err(PlanError::runtime(format!(
            "'{}' object is not iterable",
            toml_type(other)
        ))),
    }
}

/// `policy` with its entries narrowed to the cells this plan carries
/// (`applicable_skip_entries`); `source` and `content_hash` still name the
/// whole file, so the narrowing is visible.
///
/// # Errors
///
/// A runtime error when a cell or entry lacks `package`, `environment`, or
/// `gate`.
pub fn applicable_skip_entries(policy: &Object, cells: &[Object]) -> Result<Object> {
    let key = |record: &Object| -> Result<(String, String, String)> {
        Ok((
            record.require_str("package")?.to_owned(),
            record.require_str("environment")?.to_owned(),
            record.require_str("gate")?.to_owned(),
        ))
    };
    let keys: BTreeSet<(String, String, String)> = cells.iter().map(key).collect::<Result<_>>()?;
    let mut entries = Vec::new();
    for entry in policy.array_of("entries").unwrap_or(&[]) {
        let record = entry
            .as_object()
            .ok_or_else(|| PlanError::runtime("a skip-policy entry must be an object"))?;
        if keys.contains(&key(record)?) {
            entries.push(entry.clone());
        }
    }
    let mut narrowed = policy.clone();
    narrowed.insert("entries", Json::Array(entries));
    Ok(narrowed)
}
