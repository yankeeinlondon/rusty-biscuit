//! The environment capability table, `.github/ci/environments.json`, and the
//! compile contracts it declares.
//!
//! Ported from the retired Python planner: `load_environments`,
//! `validate_build_contracts`, `_validate_runtime_predicates`,
//! `_validate_producer_contract`, `_validate_compatibility`,
//! `build_contract`, `native_environments`, `capability_gap`, and
//! `backend_hostable`.

use std::collections::{BTreeSet, HashMap};

use evidence_client::canonical::load_strict;
use evidence_client::plan_contract::PolicyDate;

use super::pyfmt::{equals_int, no_such_file, repr, repr_list, str_of};
use super::{capability, display_path, truthy, validate_expiry};
use crate::doc::{Json, Object, ObjectExt, key_text};
use crate::error::{PlanError, Result};
use crate::host::Workspace;
use crate::tables::{
    CONSUMER_BUILD_FIELDS, ENVIRONMENTS_SCHEMA_VERSION, EVENT_NAMES, KNOWN_CAPABILITIES, PRODUCER_BUILD_FIELDS,
    RUNTIME_EQUAL_PREDICATES, RUNTIME_PREDICATE_FIELDS,
};

/// The environment table's path relative to the repository root.
pub const ENVIRONMENTS_TABLE: &str = ".github/ci/environments.json";

/// Larger than any table the repository could hold; the loader's bound.
const MAX_TABLE_BYTES: usize = 1 << 24;

const ENVIRONMENT_FIELDS: &[&str] = &["name", "runner", "native_key", "events", "capabilities", "build"];
const GAP_FIELDS: &[&str] = &["available", "reason", "owner", "expiry", "closes"];

fn runtime(message: impl Into<String>) -> PlanError {
    PlanError::runtime(message)
}

fn non_empty_str(value: Option<&Json>) -> bool {
    value.and_then(Json::as_str).is_some_and(|text| !text.trim().is_empty())
}

fn sorted_keys(object: &Object) -> Vec<String> {
    let mut keys: Vec<String> = object.keys().map(key_text).collect();
    keys.sort();
    keys
}

/// `object.keys() == expected` for a sorted `expected`.
fn has_exactly(object: &Object, expected: &[&str]) -> bool {
    sorted_keys(object).iter().map(String::as_str).eq(expected.iter().copied())
}

/// The table's members, in table order, after validating every record, its
/// capability governance, and its compile contract (`load_environments`).
///
/// `path` is repository-relative; messages name it under the checkout root,
/// as the reference names `root / ".github/ci/environments.json"`. A
/// capability is a boolean or a governed unavailability (`available: false`
/// with `reason`, `owner`, and an unexpired `expiry`). An absent, `null`, or
/// empty `events` list means every event; downstream readers apply that
/// default, so the record is returned as written.
///
/// # Errors
///
/// A runtime error naming the offending environment and field.
pub fn load_environments(workspace: &dyn Workspace, path: &str, today: PolicyDate) -> Result<Vec<Object>> {
    let shown = display_path(workspace, path);
    let bytes = workspace.read(path)?.ok_or_else(|| runtime(no_such_file(&shown)))?;
    let document = load_strict(&bytes, MAX_TABLE_BYTES).map_err(|problem| runtime(format!("{shown}: {problem}")))?;
    let shape = || runtime(format!("{shown}: must be an object with an 'environments' list"));
    let document = document.as_object().ok_or_else(shape)?;
    // The version is judged before any field, so a table from another
    // generation is refused as such rather than for a field it renamed.
    if !equals_int(document.get("schema_version"), ENVIRONMENTS_SCHEMA_VERSION) {
        return Err(runtime(format!(
            "{shown}: schema_version must be {ENVIRONMENTS_SCHEMA_VERSION}"
        )));
    }
    let records = document.array_of("environments").ok_or_else(shape)?;

    let mut environments = Vec::with_capacity(records.len());
    let mut names: BTreeSet<String> = BTreeSet::new();
    for (index, record) in records.iter().enumerate() {
        let Some(environment) = record.as_object() else {
            return Err(runtime(format!("environments[{index}] must be an object")));
        };
        let label = environment
            .get("name")
            .map_or_else(|| format!("<record {index}>"), str_of);
        let unknown: Vec<String> = sorted_keys(environment)
            .into_iter()
            .filter(|key| !ENVIRONMENT_FIELDS.contains(&key.as_str()))
            .collect();
        if !unknown.is_empty() {
            return Err(runtime(format!(
                "environment '{label}' has unknown field(s): {}",
                repr_list(&unknown)
            )));
        }
        for field in ["name", "runner", "native_key"] {
            if !non_empty_str(environment.get(field)) {
                return Err(runtime(format!("environment '{label}' must give a non-empty '{field}'")));
            }
        }
        validate_events(&label, environment.get("events"))?;
        let name = environment.require_str("name")?;
        if !names.insert(name.to_owned()) {
            return Err(runtime(format!("duplicate environment '{name}'")));
        }
        validate_capabilities(&label, environment.get("capabilities"), today)?;
        environments.push(environment.clone());
    }

    let runner_labels: BTreeSet<&str> = environments
        .iter()
        .filter_map(|environment| environment.str_of("runner"))
        .collect();
    for environment in &environments {
        let name = environment.require_str("name")?;
        let native_key = environment.require_str("native_key")?;
        if !runner_labels.contains(native_key) {
            return Err(runtime(format!(
                "environment '{name}' native_key '{native_key}' is not a runner label ({})",
                repr_list(&runner_labels)
            )));
        }
        let archive_only = environment
            .object_of("capabilities")
            .and_then(|capabilities| capabilities.get("archive_only"))
            == Some(&Json::Bool(true));
        if archive_only && environment.str_of("runner") == Some(name) {
            return Err(runtime(format!(
                "environment '{name}' is archive-only but names itself as its runner; an archive-only \
                 environment is hosted by another runner"
            )));
        }
    }

    validate_build_contracts(&environments)?;
    Ok(environments)
}

fn validate_events(label: &str, events: Option<&Json>) -> Result<()> {
    let refused = || {
        runtime(format!(
            "environment '{label}' must give a non-empty 'events' list drawn from {} without repeats",
            repr_list(EVENT_NAMES)
        ))
    };
    match events {
        None | Some(Json::Null) => Ok(()),
        Some(Json::Array(items)) => {
            let mut seen = BTreeSet::new();
            for item in items {
                let event = item
                    .as_str()
                    .filter(|event| EVENT_NAMES.contains(event))
                    .ok_or_else(refused)?;
                if !seen.insert(event) {
                    return Err(refused());
                }
            }
            Ok(())
        }
        Some(_) => Err(refused()),
    }
}

fn validate_capabilities(label: &str, capabilities: Option<&Json>, today: PolicyDate) -> Result<()> {
    let Some(capabilities) = capabilities.and_then(Json::as_object) else {
        return Err(runtime(format!("environment '{label}' must define a 'capabilities' object")));
    };
    let declared = sorted_keys(capabilities);
    let unknown: Vec<&String> = declared
        .iter()
        .filter(|key| !KNOWN_CAPABILITIES.contains(&key.as_str()))
        .collect();
    if !unknown.is_empty() {
        return Err(runtime(format!(
            "environment '{label}' has unknown capabilities: {}; known: {}",
            repr_list(unknown),
            repr_list(KNOWN_CAPABILITIES)
        )));
    }
    let missing: Vec<&str> = KNOWN_CAPABILITIES
        .iter()
        .copied()
        .filter(|known| !capabilities.contains(known))
        .collect();
    if !missing.is_empty() {
        return Err(runtime(format!(
            "environment '{label}' must declare every capability; missing: {}",
            repr_list(missing)
        )));
    }
    for (name, value) in capabilities.iter() {
        let name = key_text(name);
        let cap_label = format!("environment '{label}' capability '{name}'");
        if matches!(value, Json::Bool(_)) {
            continue;
        }
        if name == "archive_only" {
            return Err(runtime(format!("{cap_label} must be a boolean")));
        }
        let governed = value
            .as_object()
            .filter(|governed| governed.get("available") == Some(&Json::Bool(false)));
        let Some(governed) = governed else {
            return Err(runtime(format!(
                "{cap_label} must be a boolean or an object with 'available': false"
            )));
        };
        let unknown: Vec<String> = sorted_keys(governed)
            .into_iter()
            .filter(|key| !GAP_FIELDS.contains(&key.as_str()))
            .collect();
        if !unknown.is_empty() {
            return Err(runtime(format!("{cap_label} has unknown field(s): {}", repr_list(&unknown))));
        }
        for field in ["reason", "owner"] {
            if !non_empty_str(governed.get(field)) {
                return Err(runtime(format!(
                    "{cap_label} is a governed unavailability and must give a non-empty '{field}'"
                )));
            }
        }
        validate_expiry(&cap_label, "expiry", governed.get("expiry").unwrap_or(&Json::Null), today)?;
    }
    Ok(())
}

/// Validates every environment's compile contract and compatibility edges
/// (`validate_build_contracts`).
///
/// A native producer declares exactly [`PRODUCER_BUILD_FIELDS`]; an
/// archive-only environment exactly [`CONSUMER_BUILD_FIELDS`]. A producer
/// may execute itself and, beyond that, only an archive-only environment
/// whose `native_key` it is, with equal `arch`/`abi`/`libc`, every native
/// library it needs, and the same nextest; each archive-only environment is
/// executed by exactly its `native_key`.
///
/// # Errors
///
/// A runtime error naming the offending environment and field.
pub fn validate_build_contracts(environments: &[Object]) -> Result<()> {
    let by_name: HashMap<&str, &Object> = environments
        .iter()
        .filter_map(|environment| environment.str_of("name").map(|name| (name, environment)))
        .collect();
    // Table order. The reference iterates a `set` here, which only shows in
    // the refusal that lists more than one owner of a guest.
    let producers: Vec<&str> = native_environments(environments)?
        .into_iter()
        .map(|environment| environment.require_str("name"))
        .collect::<Result<_>>()?;
    for environment in environments {
        let name = environment.require_str("name")?;
        let Some(contract) = environment.object_of("build") else {
            return Err(runtime(format!("environment '{name}' must declare a 'build' contract")));
        };
        let is_producer = producers.contains(&name);
        let expected = if is_producer { PRODUCER_BUILD_FIELDS } else { CONSUMER_BUILD_FIELDS };
        if !has_exactly(contract, expected) {
            let declared = sorted_keys(contract);
            return Err(runtime(format!(
                "environment '{name}' build contract must declare exactly {}; got {}",
                repr_list(expected),
                repr_list(&declared)
            )));
        }
        validate_runtime_predicates(name, contract.get("runtime"))?;
        if !non_empty_str(contract.get("nextest")) {
            return Err(runtime(format!(
                "environment '{name}' build contract must give a non-empty 'nextest' version specifier"
            )));
        }
        if is_producer {
            validate_producer_contract(name, contract)?;
        }
    }

    for environment in environments {
        let name = environment.require_str("name")?;
        if !producers.contains(&name) {
            continue;
        }
        let build = build_of(environment)?;
        for executed in executes_of(build) {
            if executed == name {
                continue;
            }
            let Some(guest) = by_name.get(executed) else {
                return Err(runtime(format!(
                    "environment '{name}' declares it executes '{executed}', which is not an environment in \
                     this table"
                )));
            };
            let guest_key = guest.require_str("native_key")?;
            if !capability(guest, "archive_only")? || guest_key != name {
                return Err(runtime(format!(
                    "environment '{name}' declares it executes '{executed}', but a producer may only serve an \
                     archive-only environment it hosts (native_key '{name}'); '{executed}' names '{guest_key}'"
                )));
            }
            validate_compatibility(name, build, executed, build_of(guest)?)?;
        }
    }

    for environment in environments {
        let name = environment.require_str("name")?;
        if producers.contains(&name) {
            continue;
        }
        let mut owners = Vec::new();
        for producer in &producers {
            if executes_of(build_of(by_name[producer])?).any(|executed| executed == name) {
                owners.push(*producer);
            }
        }
        let native_key = environment.require_str("native_key")?;
        if owners != [native_key] {
            let said = if owners.is_empty() { "no producer".to_owned() } else { repr_list(&owners) };
            return Err(runtime(format!(
                "archive-only environment '{name}' must be executed by exactly its native_key '{native_key}'; \
                 the table says {said}"
            )));
        }
    }
    Ok(())
}

fn build_of(environment: &Object) -> Result<&Object> {
    environment
        .object_of("build")
        .ok_or_else(|| runtime("expected an object 'build'"))
}

fn executes_of(build: &Object) -> impl Iterator<Item = &str> {
    build.array_of("executes").unwrap_or(&[]).iter().filter_map(Json::as_str)
}

fn string_list(value: Option<&Json>) -> Option<Vec<&str>> {
    value?.as_array()?.iter().map(Json::as_str).collect()
}

fn is_sorted(items: &[&str]) -> bool {
    items.windows(2).all(|pair| pair[0] <= pair[1])
}

fn validate_runtime_predicates(label: &str, runtime_value: Option<&Json>) -> Result<()> {
    let runtime_object = runtime_value
        .and_then(Json::as_object)
        .filter(|object| has_exactly(object, RUNTIME_PREDICATE_FIELDS));
    let Some(runtime_object) = runtime_object else {
        return Err(runtime(format!(
            "environment '{label}' build.runtime must declare exactly {}",
            repr_list(RUNTIME_PREDICATE_FIELDS)
        )));
    };
    for field in RUNTIME_EQUAL_PREDICATES {
        if !non_empty_str(runtime_object.get(field)) {
            return Err(runtime(format!(
                "environment '{label}' build.runtime '{field}' must be a non-empty string"
            )));
        }
    }
    let Some(libraries) = string_list(runtime_object.get("native_libraries")) else {
        return Err(runtime(format!(
            "environment '{label}' build.runtime native_libraries must be a list of strings"
        )));
    };
    if !is_sorted(&libraries) {
        return Err(runtime(format!(
            "environment '{label}' build.runtime native_libraries must be sorted"
        )));
    }
    Ok(())
}

fn validate_producer_contract(label: &str, contract: &Object) -> Result<()> {
    for field in ["host", "target", "profile", "linker", "archive_format"] {
        if !non_empty_str(contract.get(field)) {
            return Err(runtime(format!(
                "environment '{label}' build '{field}' must be a non-empty string"
            )));
        }
    }
    if contract.str_of("rustflags").is_none() {
        return Err(runtime(format!(
            "environment '{label}' build rustflags must be a string; declare '' for none"
        )));
    }
    let Some(config) = string_list(contract.get("cargo_config")) else {
        return Err(runtime(format!(
            "environment '{label}' build cargo_config must be a list of repository-relative paths"
        )));
    };
    if !is_sorted(&config) {
        return Err(runtime(format!("environment '{label}' build cargo_config must be sorted")));
    }
    let Some(executes) = string_list(contract.get("executes")) else {
        return Err(runtime(format!(
            "environment '{label}' build executes must be a list of environment names"
        )));
    };
    if !executes.windows(2).all(|pair| pair[0] < pair[1]) {
        return Err(runtime(format!(
            "environment '{label}' build executes must be sorted and free of duplicates"
        )));
    }
    if !executes.contains(&label) {
        return Err(runtime(format!(
            "environment '{label}' build executes must include '{label}': a producer always executes what it \
             compiles"
        )));
    }
    Ok(())
}

fn validate_compatibility(producer: &str, producer_build: &Object, guest: &str, guest_build: &Object) -> Result<()> {
    let empty = Object::new();
    let producer_runtime = producer_build.object_of("runtime").unwrap_or(&empty);
    let guest_runtime = guest_build.object_of("runtime").unwrap_or(&empty);
    for field in RUNTIME_EQUAL_PREDICATES {
        let produced = producer_runtime.get(field).unwrap_or(&Json::Null);
        let consumed = guest_runtime.get(field).unwrap_or(&Json::Null);
        if produced != consumed {
            return Err(runtime(format!(
                "environment '{producer}' cannot execute in '{guest}': {field} is {} on the producer and {} on \
                 the consumer",
                repr(produced),
                repr(consumed)
            )));
        }
    }
    let provided: BTreeSet<&str> = string_list(guest_runtime.get("native_libraries"))
        .unwrap_or_default()
        .into_iter()
        .collect();
    let missing: BTreeSet<&str> = string_list(producer_runtime.get("native_libraries"))
        .unwrap_or_default()
        .into_iter()
        .filter(|library| !provided.contains(library))
        .collect();
    if !missing.is_empty() {
        return Err(runtime(format!(
            "environment '{producer}' cannot execute in '{guest}': the consumer does not provide {}",
            repr_list(missing)
        )));
    }
    let produced = producer_build.get("nextest").unwrap_or(&Json::Null);
    let consumed = guest_build.get("nextest").unwrap_or(&Json::Null);
    if produced != consumed {
        return Err(runtime(format!(
            "environment '{producer}' cannot execute in '{guest}': the archive is produced with nextest {} and \
             run with {}",
            repr(produced),
            repr(consumed)
        )));
    }
    Ok(())
}

/// The producer contract of one native environment (`build_contract`).
///
/// # Errors
///
/// A runtime error when `producer` is absent or is not a producer.
pub fn build_contract<'a>(environments: &'a [Object], producer: &str) -> Result<&'a Object> {
    environments
        .iter()
        .find(|environment| environment.str_of("name") == Some(producer))
        .and_then(|environment| environment.object_of("build"))
        .filter(|build| build.contains("executes"))
        .ok_or_else(|| {
            runtime(format!(
                "'{producer}' declares no producer build contract in the plan's environment table"
            ))
        })
}

/// The environments that are their own runner and hold a toolchain
/// (`native_environments`): every one but an archive-only guest.
///
/// # Errors
///
/// As [`capability`].
pub fn native_environments(environments: &[Object]) -> Result<Vec<&Object>> {
    let mut native = Vec::new();
    for environment in environments {
        if !capability(environment, "archive_only")?
            && environment.get("runner").is_some()
            && environment.get("runner") == environment.get("name")
        {
            native.push(environment);
        }
    }
    Ok(native)
}

/// The governance record of a governed unavailability (`capability_gap`):
/// `owner`, `reason`, `expiry`, and `closes` when declared; `None` when the
/// capability is a boolean.
///
/// # Errors
///
/// A runtime error when the environment does not declare the capability.
pub fn capability_gap(environment: &Object, name: &str) -> Result<Option<Object>> {
    let value = environment
        .object_of("capabilities")
        .and_then(|capabilities| capabilities.get(name))
        .ok_or_else(|| runtime(format!("KeyError: '{name}'")))?;
    let Some(governed) = value
        .as_object()
        .filter(|governed| governed.get("available") == Some(&Json::Bool(false)))
    else {
        return Ok(None);
    };
    let field = |key: &str| {
        governed
            .get(key)
            .cloned()
            .ok_or_else(|| runtime(format!("KeyError: '{key}'")))
    };
    let mut record = Object::new();
    record.insert("owner", field("owner")?);
    record.insert("reason", field("reason")?);
    record.insert("expiry", field("expiry")?);
    if let Some(closes) = governed.get("closes").filter(|closes| truthy(closes)) {
        record.insert("closes", closes.clone());
    }
    Ok(Some(record))
}

/// Whether an environment can host an L2 backend, looked up as the
/// capability of the backend's own name (`backend_hostable`); a backend with
/// no capability entry is not hostable.
pub fn backend_hostable(environment: &Object, backend: &str) -> bool {
    match environment
        .object_of("capabilities")
        .and_then(|capabilities| capabilities.get(backend))
    {
        None | Some(Json::Null) => false,
        Some(Json::Bool(value)) => *value,
        Some(Json::Object(governed)) => governed.get("available").is_some_and(truthy),
        Some(other) => truthy(other),
    }
}
