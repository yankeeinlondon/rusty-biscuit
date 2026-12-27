//! Build records: the archives the plan's executing test cells consume, and
//! the reporting generation's pre-overlay requirement rows.
//!
//! Ported from the retired Python planner's `build_identity`, `compatibility_reason`,
//! `derive_build_records`, `archive_demand`, `fresh_output_guards`,
//! `requirement_row`, `reporting_only_records`, and `prune_build_records`.

use std::collections::{BTreeMap, BTreeSet};

use evidence_client::plan_contract::fields::{BUILD_GATES, CI_PROFILE, FRESH_OUTPUT_PACKAGE, GATES as SCHEMA_GATES};
use evidence_client::plan_contract::reporting_mode;

use crate::doc::{Json, Object, ObjectExt, canonical, strings};
use crate::error::{PlanError, Result};
use crate::host::Workspace;
use crate::policy::{build_contract, capability, lockfile_digest, producer_of, rust_channel, truthy};
use crate::projection::{field, str_field};
use crate::selection::cells::{sorted_strings, string_list};
use crate::tables::L1_TARGET_KINDS;

/// The plan-known inputs of one build, beyond the package record and the
/// producer's contract.
#[derive(Debug, Clone, Copy)]
pub struct BuildInputs<'a> {
    /// The producer environment's name, whose `native` entry shaped the build.
    pub producer: &'a str,
    /// The planned head.
    pub source_commit: &'a str,
    /// [`lockfile_digest`].
    pub lockfile: &'a str,
    /// [`rust_channel`].
    pub rust: &'a str,
}

/// Every plan-known compile-affecting input of one package's archive
/// (`build_identity`). Its canonical text is the build key's material, so
/// the member set and the sorting are part of the key.
///
/// `record` is the plan's package record (`test_args`, `native`,
/// `archive_includes`, `sidecars`), `contract` the producer's
/// [`build_contract`], and `target_kinds` the record's `targets`.
///
/// # Errors
///
/// A `KeyError` when the record or contract lacks a member read here.
pub fn build_identity(
    record: &Object,
    contract: &Object,
    target_kinds: &[String],
    inputs: &BuildInputs<'_>,
) -> Result<Object> {
    let native = match field(record, "native")?.as_object().and_then(|native| native.get(inputs.producer)) {
        None => Vec::new(),
        Some(entries) => {
            let mut entries: Vec<String> = entries
                .as_array()
                .ok_or_else(|| PlanError::runtime("a package's 'native' entry is not a list"))?
                .iter()
                .map(|entry| entry.as_str().map(str::to_owned).ok_or_else(|| PlanError::runtime("a 'native' entry is not a string")))
                .collect::<Result<_>>()?;
            entries.sort();
            entries
        }
    };
    let contract_field = |key: &str| field(contract, key).cloned();
    Ok(crate::obj! {
        "source_commit" => inputs.source_commit,
        "lockfile" => inputs.lockfile,
        "rust" => inputs.rust,
        "nextest" => contract_field("nextest")?,
        "host" => contract_field("host")?,
        "target" => contract_field("target")?,
        "profile" => contract_field("profile")?,
        "rustflags" => contract_field("rustflags")?,
        "cargo_config" => contract_field("cargo_config")?,
        "linker" => contract_field("linker")?,
        "archive_format" => contract_field("archive_format")?,
        "package" => field(record, "package")?.clone(),
        "target_kinds" => strings(target_kinds.iter().filter(|kind| L1_TARGET_KINDS.contains(&kind.as_str()))),
        "features" => field(record, "test_args")?.clone(),
        "native" => strings(&native),
        "archive_includes" => strings(sorted_strings(record, "archive_includes")?),
        "sidecars" => strings(sorted_strings(record, "sidecars")?),
    })
}

/// Why an archive may run where the plan says it may (`compatibility_reason`).
///
/// # Errors
///
/// A `KeyError` when the contract lacks `target` or a `runtime` predicate.
pub fn compatibility_reason(producer: &str, contract: &Object, guests: &[String]) -> Result<String> {
    let predicates = contract
        .object_of("runtime")
        .ok_or_else(|| PlanError::runtime("KeyError: 'runtime'"))?;
    let base = format!(
        "{} archive produced on {producer} ({}/{}/{})",
        py_str(field(contract, "target")?),
        py_str(field(predicates, "arch")?),
        py_str(field(predicates, "abi")?),
        py_str(field(predicates, "libc")?),
    );
    if guests.is_empty() {
        return Ok(format!("{base}; consumed only by its own producer environment"));
    }
    Ok(format!(
        "{base}; also executable in {} — same architecture, ABI, and libc, hosted by {producer}",
        guests.join(", ")
    ))
}

/// A value as an f-string renders it; the contract's fields are strings.
fn py_str(value: &Json) -> String {
    match value {
        Json::String(text) => text.to_string_lossy(),
        other => crate::selection::readers::repr(Some(other)),
    }
}

/// Whether `cell` executes Cargo tests from an archive: an executing L1, L2,
/// or browser cell that is not `companions_only`.
pub fn consumes_archive(cell: &Object) -> Result<bool> {
    Ok(str_field(cell, "execution")? == "execute"
        && BUILD_GATES.contains(&str_field(cell, "gate")?)
        && !cell.get("companions_only").is_some_and(truthy))
}

/// `(cell index, producer)` for every executing test-gate cell, in cell order
/// (`archive_demand`): the cell consumes the archive of the producer that
/// declares its environment in `executes`. A companion-only cell runs no
/// Cargo test and demands none.
///
/// # Errors
///
/// As [`producer_of`], or a `KeyError` for a cell lacking a member.
pub fn archive_demand(cells: &[Object], environments: &[Object]) -> Result<Vec<(usize, String)>> {
    let mut demand = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        if consumes_archive(cell)? {
            demand.push((index, producer_of(environments, str_field(cell, "environment")?)?));
        }
    }
    Ok(demand)
}

/// One build record per distinct planned key, with its consumers attached
/// (`derive_build_records`).
///
/// Run after evidence is applied: a satisfied or gap cell creates no demand.
/// Every cell's `build` is removed and each demanding cell gets its key
/// (appended as its last member). The toolchain and lockfile are read from
/// `workspace` only when some cell demands a build. Returns the records
/// sorted by `(package, producer, key)`, each with `consumers` sorted by
/// `(environment, gate)`.
///
/// # Errors
///
/// As [`archive_demand`], [`rust_channel`], [`lockfile_digest`],
/// [`build_contract`], or a `KeyError` for a demanding cell whose package has
/// no record.
pub fn derive_build_records(
    cells: &mut [Object],
    package_records: &[Object],
    environments: &[Object],
    workspace: &dyn Workspace,
    head: &str,
) -> Result<Vec<Object>> {
    let demand = archive_demand(cells, environments)?;
    for cell in cells.iter_mut() {
        cell.remove("build");
    }
    if demand.is_empty() {
        return Ok(Vec::new());
    }
    let by_package: BTreeMap<&str, &Object> = package_records
        .iter()
        .map(|entry| Ok((str_field(entry, "package")?, entry)))
        .collect::<Result<_>>()?;
    let rust = rust_channel(workspace)?;
    let lockfile = lockfile_digest(workspace)?;

    let mut identities: BTreeMap<(String, String), Object> = BTreeMap::new();
    for (index, producer) in &demand {
        let package = str_field(&cells[*index], "package")?.to_owned();
        let slot = (package, producer.clone());
        if identities.contains_key(&slot) {
            continue;
        }
        let record = by_package
            .get(slot.0.as_str())
            .ok_or_else(|| PlanError::runtime(format!("KeyError: '{}'", slot.0)))?;
        let inputs = BuildInputs { producer, source_commit: head, lockfile: &lockfile, rust: &rust };
        let identity = build_identity(record, build_contract(environments, producer)?, &string_list(record, "targets")?, &inputs)?;
        identities.insert(slot, identity);
    }
    let key_of: BTreeMap<(String, String), String> = identities
        .iter()
        .map(|(slot, identity)| (slot.clone(), biscuit_hash::planned_build_key(&canonical(&Json::Object(identity.clone())))))
        .collect();

    let mut builds: Vec<(String, Object, Vec<Consumer>)> = Vec::new();
    for (index, producer) in &demand {
        let cell = &mut cells[*index];
        let package = str_field(cell, "package")?.to_owned();
        let slot = (package.clone(), producer.clone());
        let key = key_of[&slot].clone();
        cell.insert("build", key.as_str());
        let consumer = (str_field(cell, "environment")?.to_owned(), str_field(cell, "gate")?.to_owned());
        if let Some((_, _, consumers)) = builds.iter_mut().find(|(existing, _, _)| *existing == key) {
            consumers.push(consumer);
            continue;
        }
        let contract = build_contract(environments, producer)?;
        let executes = string_list(contract, "executes")?;
        let guests: Vec<String> = executes.iter().filter(|name| *name != producer).cloned().collect();
        let mut compatible = executes.clone();
        compatible.sort();
        let record = crate::obj! {
            "key" => key.as_str(),
            "package" => package.as_str(),
            "producer" => producer.as_str(),
            "artifact" => format!("build-{package}-{producer}-{key}"),
            "compatible_environments" => strings(&compatible),
            "compatibility_reason" => compatibility_reason(producer, contract, &guests)?,
            "consumers" => Json::Array(Vec::new()),
            "identity" => identities[&slot].clone(),
        };
        builds.push((key, record, vec![consumer]));
    }

    let mut records: Vec<Object> = builds
        .into_iter()
        .map(|(_, mut record, mut consumers)| {
            consumers.sort();
            record.insert("consumers", consumer_list(consumers));
            record
        })
        .collect();
    records.sort_by(|left, right| {
        let key = |record: &Object| ["package", "producer", "key"].map(|name| record.str_of(name).unwrap_or_default().to_owned());
        key(left).cmp(&key(right))
    });
    Ok(records)
}

/// `(environment, gate)` of a build's consumer.
type Consumer = (String, String);

fn consumer_list(consumers: Vec<Consumer>) -> Json {
    Json::Array(
        consumers
            .into_iter()
            .map(|(environment, gate)| Json::Object(crate::obj! { "environment" => environment, "gate" => gate }))
            .collect(),
    )
}

/// The `fresh_output_guards` a reporting-generation plan carries
/// (`fresh_output_guards`): one `{producer, native}` per producer that would
/// compile [`FRESH_OUTPUT_PACKAGE`] for `cells` (the dispatch cells before
/// evidence and constraints), sorted by producer; empty when no record names
/// the package.
///
/// # Errors
///
/// As [`archive_demand`].
pub fn fresh_output_guards(cells: &[Object], package_records: &[Object], environments: &[Object]) -> Result<Vec<Object>> {
    let Some(record) = package_records.iter().find(|entry| entry.str_of("package") == Some(FRESH_OUTPUT_PACKAGE)) else {
        return Ok(Vec::new());
    };
    let mut producers = BTreeSet::new();
    for (index, producer) in archive_demand(cells, environments)? {
        if cells[index].str_of("package") == Some(FRESH_OUTPUT_PACKAGE) {
            producers.insert(producer);
        }
    }
    let native = field(record, "native")?.as_object();
    producers
        .into_iter()
        .map(|producer| {
            let mut entries: Vec<String> = native
                .and_then(|native| native.strings_of(&producer))
                .unwrap_or_default();
            entries.sort();
            Ok(crate::obj! { "producer" => producer, "native" => strings(&entries) })
        })
        .collect()
}

/// One `reporting_requirements` row: what covering a selected cell takes
/// (`requirement_row`). Read from the cell before evidence or a constraint
/// shed its execution inputs; dispatch facts (build, execution, origin,
/// state, reasons) are left out.
///
/// # Errors
///
/// A `KeyError` when the cell, package record, or environment lacks a member
/// read here.
pub fn requirement_row(cell: &Object, package: &Object, environment: &Object) -> Result<Object> {
    let gate = str_field(cell, "gate")?;
    let mut companions: Vec<String> = Vec::new();
    for entry in cell.array_of("companions").unwrap_or_default() {
        let entry = entry.as_object().ok_or_else(|| PlanError::runtime("a cell's companion is not an object"))?;
        companions.push(str_field(entry, "name")?.to_owned());
    }
    companions.sort();
    let companions_only = cell.get("companions_only").is_some_and(truthy);
    let mut coverage = crate::obj! {
        "mode" => reporting_mode(gate, capability(environment, "archive_only")?, companions_only),
        "target_kinds" => field(cell, "target_kinds")?.clone(),
        "features" => field(package, "test_args")?.clone(),
        "invocation" => crate::obj! {
            "check_args" => field(package, "check_args")?.clone(),
            "runner_tools" => field(package, "runner_tools")?.clone(),
        },
        "companions" => strings(&companions),
        "gap" => cell.get("gap").cloned().unwrap_or(Json::Null),
    };
    if BUILD_GATES.contains(&gate) && !companions_only {
        coverage.insert("profile", CI_PROFILE);
    }
    if gate == "L2" {
        coverage.insert("backends", strings(optional_sorted(cell, "backends")?));
    }
    if gate == "check" {
        coverage.insert("dependents", strings(optional_sorted(cell, "dependents")?));
    }
    for name in ["test_filter", "filter_kind", "selectors"] {
        if let Some(value) = cell.get(name) {
            coverage.insert(name, value.clone());
        }
    }
    if companions_only {
        coverage.insert("companions_only", true);
    }
    if let Some(cargo_gap) = cell.get("cargo_gap") {
        coverage.insert("cargo_gap", cargo_gap.clone());
    }
    Ok(crate::obj! {
        "package" => field(cell, "package")?.clone(),
        "area" => field(cell, "area")?.clone(),
        "environment" => field(cell, "environment")?.clone(),
        "gate" => gate,
        "coverage" => coverage,
    })
}

fn optional_sorted(object: &Object, key: &str) -> Result<Vec<String>> {
    if object.contains(key) { sorted_strings(object, key) } else { Ok(Vec::new()) }
}

/// Records for the packages whose every requirement is in a deferred
/// environment (`reporting_only_records`), sorted by package.
///
/// `dispatch` are the dispatch selection's records, `wide` the records of the
/// selection over the dispatch and deferred environments, `deferred_cells`
/// the wide selection's cells in deferred environments. A package owning a
/// deferred cell and no gating dispatch record gets a copy of its wide record
/// with `gates` narrowed to the gates its deferred cells use (schema gate
/// order) and `reporting_only: true` appended.
///
/// # Errors
///
/// A `KeyError` when a record or cell lacks `package` or `gate`.
pub fn reporting_only_records(dispatch: &[Object], wide: &[Object], deferred_cells: &[Object]) -> Result<Vec<Object>> {
    let owners: BTreeSet<&str> = deferred_cells.iter().map(|cell| str_field(cell, "package")).collect::<Result<_>>()?;
    let mut owned = BTreeSet::new();
    for record in dispatch {
        if truthy(field(record, "gates")?) {
            owned.insert(str_field(record, "package")?);
        }
    }
    let mut records = Vec::new();
    for record in wide {
        let name = str_field(record, "package")?;
        if !owners.contains(name) || owned.contains(name) {
            continue;
        }
        let mut gates = BTreeSet::new();
        for cell in deferred_cells {
            if str_field(cell, "package")? == name {
                gates.insert(str_field(cell, "gate")?);
            }
        }
        let mut copy = record.clone();
        copy.insert("gates", strings(SCHEMA_GATES.iter().filter(|gate| gates.contains(**gate))));
        copy.insert("reporting_only", true);
        records.push(copy);
    }
    records.sort_by(|left, right| left.str_of("package").cmp(&right.str_of("package")));
    Ok(records)
}

/// Drops the consumer demand verified evidence removed
/// (`prune_build_records`): a cell that no longer executes a test gate loses
/// its `build`, and a record left with no consumer is removed. Never derives
/// a key. Kept records keep their member order with `consumers` recomputed
/// from the cells and sorted by `(environment, gate)`.
///
/// # Errors
///
/// A `KeyError` when a cell or record lacks a member read here.
pub fn prune_build_records(builds: &[Object], cells: &mut [Object]) -> Result<Vec<Object>> {
    let mut demanded: Vec<(Json, Vec<Consumer>)> = Vec::new();
    for cell in cells.iter_mut() {
        if !consumes_archive(cell)? {
            cell.remove("build");
            continue;
        }
        let Some(key) = cell.get("build").cloned() else { continue };
        let consumer = (str_field(cell, "environment")?.to_owned(), str_field(cell, "gate")?.to_owned());
        match demanded.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, consumers)) => consumers.push(consumer),
            None => demanded.push((key, vec![consumer])),
        }
    }
    let mut kept = Vec::new();
    for record in builds {
        let key = field(record, "key")?;
        let Some((_, consumers)) = demanded.iter().find(|(existing, _)| existing == key) else {
            continue;
        };
        let mut consumers = consumers.clone();
        consumers.sort();
        let mut record = record.clone();
        record.insert("consumers", consumer_list(consumers));
        kept.push(record);
    }
    Ok(kept)
}
