//! Component coverage contracts: the one digest-map reader every coverage
//! entry (a plan row's `required_cells`, an anchor input's `covered_cells`, a
//! certification's `covered_cells`) and a plan row's `component_coverage`
//! share.
//!
//! A coverage entry for a maintenance-bearing cell carries `components`, a
//! map from [`COVERAGE_COMPONENTS`] to a coverage contract digest, and its
//! `contract` is [`component_contract`] of that map. An entry without
//! `components` keeps its legacy meaning: one whole-cell digest. A legacy
//! digest equal to the current `ordinary` digest proves that component alone
//! ([`proven_components`]). See `evidence-client/docs/anchors.md`.

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::python::repr_string;
use crate::canonical::{Json, Object, canonical, identity};

use super::fields::GATES;
use super::support::{array, is_hex, is_in, nonempty_str, object, text};

/// The component names a coverage entry may carry, sorted.
pub const COVERAGE_COMPONENTS: &[&str] = &["maintenance", "ordinary"];
/// The component a legacy whole-cell digest can prove.
pub const ORDINARY_COMPONENT: &str = "ordinary";
/// The component a maintenance attachment proves.
pub const MAINTENANCE_COMPONENT: &str = "maintenance";

/// Component name to coverage contract digest.
pub type ComponentDigests = BTreeMap<String, String>;

/// The aggregate `contract` of a component map: SHA-256 of its canonical
/// JSON object.
pub fn component_contract(components: &ComponentDigests) -> String {
    let mut object = Object::new();
    for (name, digest) in components {
        object.insert(name, Json::string(digest));
    }
    identity(&canonical(&Json::Object(object)))
}

/// The shared digest-map reader: `value` must be an object whose members are
/// recognized component names, each a 64-hex coverage contract digest, and,
/// when `nonempty`, it must name at least one.
///
/// # Errors
///
/// One `malformed-receipt` problem naming `where_`.
pub fn digest_map(where_: &str, value: Option<&Json>, nonempty: bool) -> Result<ComponentDigests, String> {
    let Some(map) = object(value) else {
        return Err(format!(
            "malformed-receipt: {where_} must be an object mapping ordinary or maintenance to a coverage contract digest"
        ));
    };
    if nonempty && map.is_empty() {
        return Err(format!("malformed-receipt: {where_} must name at least one component"));
    }
    let mut digests = ComponentDigests::new();
    for (name, digest) in map.iter() {
        let Some(known) = COVERAGE_COMPONENTS.iter().find(|known| **known == name.to_string_lossy()) else {
            return Err(format!(
                "malformed-receipt: {where_} names unknown component {}; expected 'maintenance' or 'ordinary'",
                repr_string(name)
            ));
        };
        let Some(digest) = digest.as_str().filter(|digest| is_hex(digest, 64, 64)) else {
            return Err(format!("malformed-receipt: {where_} {known} must be 64 lowercase hex digits"));
        };
        digests.insert((*known).to_owned(), digest.to_owned());
    }
    Ok(digests)
}

/// A coverage entry's `components`: `None` when absent (a legacy entry),
/// otherwise the nonempty map whose [`component_contract`] must be the
/// entry's `contract`.
///
/// # Errors
///
/// As [`digest_map`], or when `contract` is not the map's aggregate.
pub fn entry_components(where_: &str, entry: &Object) -> Result<Option<ComponentDigests>, String> {
    if !entry.contains("components") {
        return Ok(None);
    }
    let components = digest_map(&format!("{where_} components"), entry.get("components"), true)?;
    if entry.get("contract").and_then(Json::as_str) != Some(component_contract(&components).as_str()) {
        return Err(format!("malformed-receipt: {where_} contract is not the digest of its components"));
    }
    Ok(Some(components))
}

/// The components of `required` an earlier proof establishes: every
/// component whose digest the proof's `held` map records, or, for a legacy
/// proof with no map, `ordinary` when its whole-cell `held_contract` is
/// today's ordinary digest.
pub fn proven_components(
    held_contract: &str,
    held: Option<&ComponentDigests>,
    required: &ComponentDigests,
) -> BTreeSet<String> {
    required
        .iter()
        .filter(|(name, digest)| match held {
            Some(held) => held.get(*name) == Some(*digest),
            None => name.as_str() == ORDINARY_COMPONENT && held_contract == digest.as_str(),
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// One `component_coverage` entry of a plan's coverage anchor row: which of
/// a maintenance-bearing required cell's components this plan's own cell
/// carries (`selected`, the digests of what it actually runs) and which come
/// from the row's anchor (`inherited`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentCoverage {
    pub selected: ComponentDigests,
    pub inherited: ComponentDigests,
}

/// Reads a row's `component_coverage`, keyed by `(package, gate)`, against
/// the row's `required` component maps. Absent reads as empty.
///
/// # Errors
///
/// The first problem: a non-list, an entry that is not exactly `{package,
/// gate, selected, inherited}` naming a required cell with components, a
/// repeated cell, a malformed digest map, a component both selected and
/// inherited, a component the required cell does not carry, an inherited
/// digest that is not the required one, or a required cell with components
/// and no entry. A required component named by neither map is not refused
/// here: certification refuses to cover the cell.
pub fn read_component_coverage(
    where_: &str,
    value: Option<&Json>,
    required: &BTreeMap<(String, String), ComponentDigests>,
) -> Result<BTreeMap<(String, String), ComponentCoverage>, String> {
    let entries = match value {
        None => &[][..],
        Some(_) => array(value).ok_or_else(|| format!("malformed-receipt: {where_} must be a list"))?,
    };
    let mut read = BTreeMap::new();
    for entry in entries {
        let shaped = entry.as_object().filter(|entry| {
            entry.len() == 4
                && ["package", "gate", "selected", "inherited"].iter().all(|name| entry.contains(name))
                && nonempty_str(entry.get("package"))
                && is_in(entry.get("gate"), GATES)
        });
        let Some(entry) = shaped else {
            return Err(format!(
                "malformed-receipt: {where_} entries are exactly {{package, gate, selected, inherited}} with a known gate"
            ));
        };
        let package = text(entry.get("package")).map(|name| name.to_string_lossy()).unwrap_or_default();
        let gate = text(entry.get("gate")).map(|name| name.to_string_lossy()).unwrap_or_default();
        let label = format!("{where_} {package}/{gate}");
        let key = (package, gate);
        let Some(components) = required.get(&key) else {
            return Err(format!("malformed-receipt: {label} is not a required cell with components"));
        };
        let selected = digest_map(&format!("{label} selected"), entry.get("selected"), false)?;
        let inherited = digest_map(&format!("{label} inherited"), entry.get("inherited"), false)?;
        if selected.keys().any(|name| inherited.contains_key(name)) {
            return Err(format!("malformed-receipt: {label} both selects and inherits a component"));
        }
        if let Some(extra) = selected.keys().chain(inherited.keys()).find(|name| !components.contains_key(*name)) {
            return Err(format!("malformed-receipt: {label} names component {extra}, which its required cell does not carry"));
        }
        if inherited.iter().any(|(name, digest)| components.get(name) != Some(digest)) {
            return Err(format!("malformed-receipt: {label} inherits a component under another digest"));
        }
        if read.insert(key, ComponentCoverage { selected, inherited }).is_some() {
            return Err(format!("malformed-receipt: {label} is listed twice"));
        }
    }
    if let Some((package, gate)) = required.keys().find(|key| !read.contains_key(*key)) {
        return Err(format!("malformed-receipt: {where_} has no entry for {package}/{gate}, whose required cell has components"));
    }
    Ok(read)
}
