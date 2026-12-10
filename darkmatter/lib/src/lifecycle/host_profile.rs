//! A host's lifecycle profile as passive data: the JSON companion that carries
//! a host's Rust event registration and lifecycle parse options to a process
//! that cannot run that registration (the editor).
//!
//! A host whose events, renames, per-event globals, or accepted verbs differ
//! from the `md` host's ships the artifact as the `lifecycle` member of its
//! registration bundle, written with one call ([`lifecycle_artifact`]). A
//! reader rebuilds an [`EventRegistry`] and [`LifecycleParseOptions`] from it
//! ([`HostLifecycleProfile::from_artifact_at`]) through the same registration
//! calls the host makes, so a registration the artifact cannot carry fails
//! exactly as it would in the host. The library's one scoped walk
//! ([`super::lifecycle_call_checks`]) then types the document's lifecycle as
//! the host's runtime does. Nothing in a profile runs: it has no services,
//! handlers, or effects.
//!
//! Like the facts artifact of a host function catalog, the file is versioned
//! against the host's global catalog: `catalog_hash` is the
//! [`namespace_catalog_hash`](crate::config::registration::namespaces::namespace_catalog_hash)
//! of the namespace files (and every bundled file they import) the catalog
//! was prepared from. The writer emits deterministic bytes (keys sorted at
//! every level, pretty-printed, one trailing newline), and the reader is
//! strict: a duplicate key, trailing content, an unknown field, or a field
//! that is absent, `null` where `null` means nothing, or of the wrong type is
//! never defaulted. Any problem makes the whole profile unusable, with a
//! human-readable reason.
//!
//! ```json
//! {
//!   "catalog_hash": "<BLAKE3 hex of the namespace digest map>",
//!   "effects": ["doorbell", "sad-trombone"],
//!   "errors": [
//!     { "code": "composition.unknown_current_member", "detail": ["path"] }
//!   ],
//!   "events": [
//!     { "actions": ["communicate", "expression", "flow"], "core": "initialize",
//!       "globals": { "declarations": [ … ], "scope": "claudine.initialize" },
//!       "name": "initialize", "position": null, "role": null },
//!     { "actions": [ … ], "core": null, "globals": { … }, "name": "success",
//!       "position": "after-composition", "role": "terminal-outcome" }
//!   ],
//!   "format_version": 3,
//!   "global_catalog": true,
//!   "host": "claudine",
//!   "host_globals": ["loop", "group"],
//!   "outcome_pair": { "downgrades": [["success", "failure"]], "failed": "failure", "succeeded": "success" },
//!   "unknown_verbs": "reject"
//! }
//! ```
//!
//! `events` lists Darkmatter's five events in [`CoreEvent::ALL`] order (with
//! the host's spelling as `name`), then the host's own in registration order.
//! A declaration's `availability` is `"available"`, `"execution-dependent"`,
//! or `{ "unavailable": { "code": …, "parameters": { … } } }`. `unknown_verbs`
//! is `"reject"`, `"ignore"`, or `{ "ignore_unprovided": [verbs] }`. `effects`
//! lists the effect names the host's `is_known_effect` accepts; the rebuilt
//! predicate compares names by their lowercase letters and digits alone, the
//! rule Playa's lookup falls back to. `errors` lists, sorted by `code`, each
//! error code the host registers with the names of the `err.detail` fields
//! that code declares; the editor reads it to complete and check `err.code`
//! comparisons and `err.detail` reads (empty when the host publishes none).
//! With `global_catalog: true`, every
//! `host_globals` name must be a namespace the catalog declares.
//! Registration further requires every root the artifact binds to be
//! declared, whatever `global_catalog` says ([`undeclared_root`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, OnceLock};


use serde_json::{Map, Value, json};

use super::parse::{LifecycleParseOptions, UnknownVerbPolicy};
use super::registry::{
    ActionType, ActionTypes, CoreEvent, EventDescriptor, EventId, EventRegistry, OutcomePair, Position, Role,
};
use crate::markdown::Frontmatter;
use crate::markdown::compose::expression::host::FactsArtifact;
use crate::markdown::compose::expression::host::artifact::{self, ReasonSite, describe, field_segments, sorted};
use crate::markdown::compose::expression::{Availability, BindingView, ScopeId, UnavailabilityReason};
use crate::markdown::schemas::catalog::{CatalogHandle, GlobalCatalog};

/// The artifact format this library writes and reads.
pub const LIFECYCLE_ARTIFACT_FORMAT_VERSION: u64 = 3;

const TOP_FIELDS: &[&str] = &[
    "catalog_hash",
    "effects",
    "errors",
    "events",
    "format_version",
    "global_catalog",
    "host",
    "host_globals",
    "outcome_pair",
    "unknown_verbs",
];
const EVENT_FIELDS: &[&str] = &["actions", "core", "globals", "name", "position", "role"];
const VIEW_FIELDS: &[&str] = &["declarations", "scope"];
const DECLARATION_FIELDS: &[&str] = &["availability", "description", "root"];
const REASON_FIELDS: &[&str] = &["code", "parameters"];
const PAIR_FIELDS: &[&str] = &["downgrades", "failed", "succeeded"];
const ERROR_FIELDS: &[&str] = &["code", "detail"];

/// Darkmatter's generic late globals, which every registry declares first.
const GENERIC_GLOBALS: [&str; 2] = ["err", "timing"];

const ACTION_TYPES: [(ActionType, &str); 4] = [
    (ActionType::Communicate, "communicate"),
    (ActionType::Expression, "expression"),
    (ActionType::Flow, "flow"),
    (ActionType::Shell, "shell"),
];

/// The lifecycle artifact of the host whose profile `options` is, for the
/// host global catalog whose
/// [`namespace_catalog_hash`](crate::config::registration::namespaces::namespace_catalog_hash)
/// is `catalog_hash`: its registry's events,
/// renames, per-event globals and action types, outcome pair, and late
/// globals, its unknown-verb policy, and those of `effect_names` its
/// `is_known_effect` accepts, plus the catalog's hash and
/// [`LIFECYCLE_ARTIFACT_FORMAT_VERSION`]. The bytes depend only on these.
/// Built-in hosts publish the active event catalog; external hosts supply their inventory.
pub fn lifecycle_artifact(options: &LifecycleParseOptions<'_>, effect_names: &[&str], catalog_hash: &str) -> String {
    lifecycle_artifact_with_errors(options, effect_names, catalog_hash, &[])
}

/// [`lifecycle_artifact`] that also publishes `errors`: each error code the
/// host registers, with the names of the `err.detail` fields it declares.
/// Written sorted by code; a code listed twice keeps its first entry.
pub fn lifecycle_artifact_with_errors(
    options: &LifecycleParseOptions<'_>,
    effect_names: &[&str],
    catalog_hash: &str,
    errors: &[(&str, &[&str])],
) -> String {
    let active = builtin_error_codes(options.registry.host());
    let borrowed: Vec<(&str, Vec<&str>)> = active.iter()
        .map(|(code, detail)| (code.as_str(), detail.iter().map(String::as_str).collect())).collect();
    let builtin: Vec<(&str, &[&str])> = borrowed.iter().map(|(code, detail)| (*code, detail.as_slice())).collect();
    let errors = if matches!(options.registry.host(), "md" | "claudine") { builtin.as_slice() } else { errors };
    let mut codes: Vec<&(&str, &[&str])> = errors.iter().collect();
    codes.sort_by_key(|(code, _)| *code);
    codes.dedup_by_key(|(code, _)| *code);
    let errors: Vec<Value> = codes.into_iter().map(|(code, detail)| json!({ "code": code, "detail": detail })).collect();
    let registry = options.registry;
    let mut events: Vec<Value> = CoreEvent::ALL
        .into_iter()
        .map(|event| event_entry(registry, EventId::core(event), Some(event)))
        .collect();
    events.extend(registry.host_events().map(|id| event_entry(registry, id, None)));
    let pair = match (registry.succeeded_alternative(), registry.failed_alternative()) {
        (Some(succeeded), Some(failed)) => {
            let downgrades: Vec<Value> = [succeeded, EventId::core(CoreEvent::Failed)]
                .into_iter()
                .filter_map(|from| {
                    registry.downgrade_target(from).map(|to| json!([registry.name(from), registry.name(to)]))
                })
                .collect();
            json!({
                "succeeded": registry.name(succeeded),
                "failed": registry.name(failed),
                "downgrades": downgrades,
            })
        }
        _ => Value::Null,
    };
    let host_globals: Vec<&str> =
        registry.host_globals().iter().map(AsRef::as_ref).filter(|name| !GENERIC_GLOBALS.contains(name)).collect();
    let unknown_verbs = match &options.unknown_verbs {
        UnknownVerbPolicy::Reject => json!("reject"),
        UnknownVerbPolicy::Ignore => json!("ignore"),
        UnknownVerbPolicy::IgnoreUnprovided(verbs) => json!({ "ignore_unprovided": verbs.iter().collect::<Vec<_>>() }),
    };
    let effects: BTreeSet<&str> = effect_names.iter().copied().filter(|name| (options.is_known_effect)(name)).collect();
    let root = json!({
        "catalog_hash": catalog_hash,
        "effects": effects.into_iter().collect::<Vec<_>>(),
        "errors": errors,
        "events": events,
        "format_version": LIFECYCLE_ARTIFACT_FORMAT_VERSION,
        "global_catalog": registry.global_catalog().is_some(),
        "host": registry.host(),
        "host_globals": host_globals,
        "outcome_pair": pair,
        "unknown_verbs": unknown_verbs,
    });
    let mut text = serde_json::to_string_pretty(&sorted(root)).expect("a JSON value serializes");
    text.push('\n');
    text
}

/// Built-in event inventory and retained routine context, with template detail
/// names, built once per host for the process. Empty for any other host, whose
/// own metadata is authoritative.
pub fn builtin_error_codes(host: &str) -> &'static BTreeMap<String, Vec<String>> {
    static MD: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    static CLAUDINE: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    static EMPTY: BTreeMap<String, Vec<String>> = BTreeMap::new();
    match host {
        "md" => MD.get_or_init(|| build_error_codes(host)),
        "claudine" => CLAUDINE.get_or_init(|| build_error_codes(host)),
        _ => &EMPTY,
    }
}

fn build_error_codes(host: &str) -> BTreeMap<String, Vec<String>> {
    let mut codes: BTreeMap<String, Vec<String>> = crate::user_events::catalog::ACTIVE_CLASSIFICATIONS.iter().filter(|code| {
        host == "claudine" || !matches!(code.split('/').next(),
            Some("agent" | "changes" | "integration" | "loop" | "output" | "sequence" | "session"))
    }).map(|code| {
        let classification = code.parse().expect("active classification is registered");
        let detail = crate::user_events::catalog::embedded_detail(classification)
            .expect("active classification has a valid template")
            .expect("active classification has a template");
        ((*code).to_string(), detail.field_names().to_vec())
    }).collect();
    if host == "claudine" {
        codes.insert("composition.cancelled".to_string(), ["group", "leg", "cause"].map(str::to_string).to_vec());
    }
    codes
}

fn event_entry(registry: &EventRegistry, id: EventId, core: Option<CoreEvent>) -> Value {
    let actions: Vec<&str> = ACTION_TYPES
        .iter()
        .filter(|(action, _)| registry.actions(id).contains(*action))
        .map(|(_, name)| *name)
        .collect();
    let view = registry.globals(id);
    let declarations: Vec<Value> = view
        .globals()
        .map(|global| {
            let availability = match global.availability() {
                Availability::Available => json!("available"),
                Availability::ExecutionDependent => json!("execution-dependent"),
                Availability::Unavailable(reason) => {
                    json!({ "unavailable": { "code": reason.code(), "parameters": reason.parameters() } })
                }
            };
            json!({ "root": global.root(), "description": global.description(), "availability": availability })
        })
        .collect();
    json!({
        "name": registry.name(id),
        "core": core.map(CoreEvent::darkmatter_name),
        "position": registry.position(id).map(Position::as_str),
        "role": registry.role(id).map(Role::as_str),
        "actions": actions,
        "globals": { "scope": view.scope().as_str(), "declarations": declarations },
    })
}

/// A host's lifecycle profile rebuilt from its artifact: the event registry
/// and parse options the host's runtime parses and types a lifecycle with.
#[derive(Clone)]
pub struct HostLifecycleProfile {
    registry: Arc<EventRegistry>,
    unknown_verbs: UnknownVerbPolicy,
    is_known_effect: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    error_codes: Arc<BTreeMap<String, Vec<String>>>,
}

impl std::fmt::Debug for HostLifecycleProfile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HostLifecycleProfile")
            .field("registry", &self.registry)
            .field("unknown_verbs", &self.unknown_verbs)
            .field("error_codes", &self.error_codes)
            .finish_non_exhaustive()
    }
}

/// An effect name reduced to what Playa's fallback lookup compares.
fn effect_key(name: &str) -> String {
    name.chars().filter(|ch| ch.is_alphanumeric()).collect::<String>().to_lowercase()
}

impl HostLifecycleProfile {
    /// The host's event registry.
    pub fn registry(&self) -> &Arc<EventRegistry> {
        &self.registry
    }

    /// Whether `name` is an effect the host knows.
    pub fn is_known_effect(&self, name: &str) -> bool {
        (self.is_known_effect)(name)
    }

    /// The error codes the host registers, each with the names of the
    /// `err.detail` fields it declares; empty when the artifact lists none.
    pub fn error_codes(&self) -> &BTreeMap<String, Vec<String>> {
        &self.error_codes
    }

    /// The host's parse options, with `authored` giving `set:` mappings their
    /// authored key order. The parsed value is read as authored
    /// ([`LifecycleParseOptions::authored_values`] is `None`).
    pub fn parse_options<'a>(&'a self, authored: Option<&'a Frontmatter>) -> LifecycleParseOptions<'a> {
        LifecycleParseOptions {
            is_known_effect: &*self.is_known_effect,
            authored,
            authored_values: None,
            unknown_verbs: self.unknown_verbs.clone(),
            registry: &self.registry,
        }
    }

    /// The profile `artifact` records for `catalog`, whose
    /// [`namespace_catalog_hash`](crate::config::registration::namespaces::namespace_catalog_hash)
    /// is `catalog_hash`; `artifact_path` is where `artifact` was read, and
    /// errors name it. The registry types the host's globals with `catalog`
    /// when the host registered its catalog. Passive: nothing is run.
    ///
    /// The profile owns what it reads: its registry holds the catalog, the
    /// late-global names, and the `ignore_unprovided` verbs, and releases
    /// them when the last holder of the profile or registry drops.
    ///
    /// ## Errors
    ///
    /// A human-readable reason naming the artifact when it is absent or
    /// unreadable, is not strict JSON, records another catalog's hash or an
    /// unknown format (format 1 included), has a field it should not or lacks
    /// one it should, binds a host global the catalog does not declare, or
    /// records a registration the registry refuses (an outcome alternative
    /// with no event, a renamed fixed event, a reserved root, …).
    pub fn from_artifact_at(
        catalog: impl Into<CatalogHandle>,
        catalog_hash: &str,
        artifact_path: &Path,
        artifact: FactsArtifact<'_>,
    ) -> Result<Self, String> {
        Self::from_artifact_located(catalog, catalog_hash, artifact_path, artifact).map_err(|(message, _)| message)
    }

    /// [`Self::from_artifact_at`], whose error also says where in the
    /// artifact's text the reason is about, when it names a field.
    pub(crate) fn from_artifact_located(
        catalog: impl Into<CatalogHandle>,
        catalog_hash: &str,
        artifact_path: &Path,
        artifact: FactsArtifact<'_>,
    ) -> Result<Self, (String, Option<ReasonSite>)> {
        let file = format!("the lifecycle artifact `{}`", artifact_path.display());
        read(catalog.into(), catalog_hash, artifact).map_err(|refusal| (format!("{file} {}", refusal.reason), refusal.site))
    }
}

/// The first root the lifecycle artifact `text` binds that neither
/// Darkmatter's own catalog (`err`, `timing`) nor the host's namespace
/// `catalog` declares, with the JSON pointer segments of the string naming
/// it. Every event's declaration roots are checked, in `events` order, then
/// `host_globals`, whatever `global_catalog` says. Shapes the reader refuses
/// are skipped, so call it on text [`HostLifecycleProfile::from_artifact_at`]
/// accepted; registration refuses an artifact for which it is `Some`.
pub fn undeclared_root(text: &str, catalog: &GlobalCatalog) -> Option<(Vec<String>, String)> {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text) else { return None };
    let mut roots = Vec::new();
    for (event, entry) in root.get("events").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let declarations = entry.pointer("/globals/declarations").and_then(Value::as_array);
        for (index, declaration) in declarations.into_iter().flatten().enumerate() {
            if let Some(name) = declaration.get("root").and_then(Value::as_str) {
                let segments = ["events", &event.to_string(), "globals", "declarations", &index.to_string(), "root"];
                roots.push((segments.map(str::to_string).to_vec(), name));
            }
        }
    }
    for (index, name) in root.get("host_globals").and_then(Value::as_array).into_iter().flatten().enumerate() {
        if let Some(name) = name.as_str() {
            roots.push((vec!["host_globals".to_string(), index.to_string()], name));
        }
    }
    roots
        .into_iter()
        .find(|(_, name)| GlobalCatalog::darkmatter().global(name).is_none() && catalog.global(name).is_none())
        .map(|(segments, name)| (segments, name.to_string()))
}

// ── reader ──────────────────────────────────────────────────────────────────

/// Why the reader refuses the artifact. `reason` completes a sentence naming
/// the file; `site` is the value it is about, recorded where it is judged, so
/// nothing reads the reason back for it. `None` for a reason about no value
/// of the artifact (a registration the registry refuses, an unreadable file).
struct Refusal {
    reason: String,
    site: Option<ReasonSite>,
}

impl Refusal {
    /// At `field`, the path the reader's reasons name it by
    /// (`events[0].globals`); the empty path is the artifact's root.
    fn at(field: &str, reason: impl Into<String>) -> Self {
        Self { reason: reason.into(), site: Some(ReasonSite::Field(field_segments(field))) }
    }

    /// At the member `key` of the object at `owner`.
    fn at_key(owner: &str, key: &str, reason: String) -> Self {
        let mut segments = field_segments(owner);
        segments.push(key.to_string());
        Self { reason, site: Some(ReasonSite::Field(segments)) }
    }

    fn unsited(reason: String) -> Self {
        Self { reason, site: None }
    }
}

// The artifact module's strict field readers, each refusal sited: an absent
// field at the object that lacks it, any other at the field.

fn required<'v>(object: &'v Map<String, Value>, key: &str) -> Result<&'v Value, Refusal> {
    artifact::required(object, key)
        .map_err(|reason| if object.contains_key(key) { Refusal::at_key("", key, reason) } else { Refusal::at("", reason) })
}

fn required_in<'v>(object: &'v Map<String, Value>, key: &str, owner: &str) -> Result<&'v Value, Refusal> {
    artifact::required_in(object, key, owner)
        .map_err(|reason| if object.contains_key(key) { Refusal::at_key(owner, key, reason) } else { Refusal::at(owner, reason) })
}

fn nullable<'v>(object: &'v Map<String, Value>, key: &str) -> Result<Option<&'v Value>, Refusal> {
    artifact::nullable(object, key).map_err(|reason| Refusal::at("", reason))
}

fn string<'v>(value: &'v Value, field: &str) -> Result<&'v str, Refusal> {
    artifact::string(value, field).map_err(|reason| Refusal::at(field, reason))
}

fn array<'v>(value: &'v Value, field: &str) -> Result<&'v Vec<Value>, Refusal> {
    artifact::array(value, field).map_err(|reason| Refusal::at(field, reason))
}

fn object<'v>(value: &'v Value, field: &str) -> Result<&'v Map<String, Value>, Refusal> {
    artifact::object(value, field).map_err(|reason| Refusal::at(field, reason))
}

/// [`artifact::reject_unknown`] for the object at `owner` (the root when
/// empty), sited at the unknown field.
fn reject_unknown(object: &Map<String, Value>, known: &[&str], owner: &str) -> Result<(), Refusal> {
    let Err(reason) = artifact::reject_unknown(object, known) else {
        return Ok(());
    };
    let reason = if owner.is_empty() { reason } else { format!("`{owner}` {reason}") };
    Err(match object.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Refusal::at_key(owner, key, reason),
        None => Refusal::at(owner, reason),
    })
}

fn read(catalog: CatalogHandle, expected: &str, artifact: FactsArtifact<'_>) -> Result<HostLifecycleProfile, Refusal> {
    let text = match artifact {
        FactsArtifact::Text(text) => text,
        FactsArtifact::Absent => return Err(Refusal::at("", "is absent")),
        FactsArtifact::Unreadable(error) => return Err(Refusal::unsited(format!("cannot be read: {error}"))),
    };
    let root = artifact::parse_strict_sited(text).map_err(|(reason, site)| Refusal { reason, site })?;
    let Value::Object(root) = root else {
        return Err(Refusal::at("", format!("is {} instead of an object", describe(&root))));
    };
    reject_unknown(&root, TOP_FIELDS, "")?;
    let version = required(&root, "format_version")?;
    match version.as_u64() {
        Some(LIFECYCLE_ARTIFACT_FORMAT_VERSION) => {}
        Some(other) => {
            return Err(Refusal::at(
                "format_version",
                format!("has unknown `format_version` {other}; this reader understands {LIFECYCLE_ARTIFACT_FORMAT_VERSION}"),
            ));
        }
        None => {
            return Err(Refusal::at("format_version", format!("has `format_version` {} instead of an integer", describe(version))));
        }
    }
    let hash = string(required(&root, "catalog_hash")?, "catalog_hash")?;
    if hash != expected {
        return Err(Refusal::at(
            "catalog_hash",
            format!("records catalog hash `{hash}`, but the loaded catalog's hash is `{expected}`; regenerate the artifact"),
        ));
    }
    let host = string(required(&root, "host")?, "host")?;
    let mut registry = EventRegistry::new(host);
    let refused = |error: super::registry::RegistrationError| {
        Refusal::unsited(format!("records a registration the registry refuses: {error}"))
    };

    let events = array(required(&root, "events")?, "events")?;
    let mut cores = BTreeSet::new();
    for (index, entry) in events.iter().enumerate() {
        let field = format!("events[{index}]");
        let entry = object(entry, &field)?;
        reject_unknown(entry, EVENT_FIELDS, &field)?;
        let name = string(required_in(entry, "name", &field)?, &format!("{field}.name"))?;
        let actions = action_types(required_in(entry, "actions", &field)?, &format!("{field}.actions"))?;
        let view = Arc::new(binding_view(required_in(entry, "globals", &field)?, &format!("{field}.globals"))?);
        let core = optional_string(entry, "core", &field)?;
        let position = optional_string(entry, "position", &field)?;
        let role = optional_string(entry, "role", &field)?;
        match core {
            Some(core) => {
                let Some(event) = CoreEvent::ALL.into_iter().find(|event| event.darkmatter_name() == core) else {
                    return Err(Refusal::at(
                        &format!("{field}.core"),
                        format!("has `{field}.core` `{core}`, which is not a Darkmatter event"),
                    ));
                };
                if !cores.insert(event) {
                    return Err(Refusal::at("events", format!("lists Darkmatter event `{core}` twice")));
                }
                if position.is_some() || role.is_some() {
                    return Err(Refusal::at(&field, format!("gives Darkmatter event `{core}` a position or role at `{field}`")));
                }
                if name != core {
                    registry.rename(event, name).map_err(refused)?;
                }
                registry.declare_core_actions(event, actions).map_err(refused)?;
                registry.declare_core_globals(event, view).map_err(refused)?;
            }
            None => {
                let position: Position = position
                    .ok_or_else(|| Refusal::at(&field, format!("has no `{field}.position` for host event `{name}`")))?
                    .parse()
                    .map_err(|error| Refusal::at(&format!("{field}.position"), format!("has `{field}.position`: {error}")))?;
                let role: Role = role
                    .ok_or_else(|| Refusal::at(&field, format!("has no `{field}.role` for host event `{name}`")))?
                    .parse()
                    .map_err(|error| Refusal::at(&format!("{field}.role"), format!("has `{field}.role`: {error}")))?;
                registry
                    .register(EventDescriptor::new(name, position, role, view).with_actions(actions))
                    .map_err(refused)?;
            }
        }
    }
    if cores.len() != CoreEvent::ALL.len() {
        return Err(Refusal::at("events", "does not list every Darkmatter event"));
    }

    if let Some(pair) = nullable(&root, "outcome_pair")? {
        let pair = object(pair, "outcome_pair")?;
        reject_unknown(pair, PAIR_FIELDS, "outcome_pair")?;
        let succeeded = string(required_in(pair, "succeeded", "outcome_pair")?, "outcome_pair.succeeded")?;
        let failed = string(required_in(pair, "failed", "outcome_pair")?, "outcome_pair.failed")?;
        let mut outcome = OutcomePair::new(succeeded, failed);
        for (index, downgrade) in array(required_in(pair, "downgrades", "outcome_pair")?, "outcome_pair.downgrades")?
            .iter()
            .enumerate()
        {
            let field = format!("outcome_pair.downgrades[{index}]");
            match array(downgrade, &field)?.as_slice() {
                [from, to] => {
                    outcome = outcome.downgrade(string(from, &format!("{field}[0]"))?, string(to, &format!("{field}[1]"))?);
                }
                other => return Err(Refusal::at(&field, format!("has `{field}` with {} items instead of two", other.len()))),
            }
        }
        registry.register_outcome_pair(outcome).map_err(refused)?;
    }

    let with_catalog = match required(&root, "global_catalog")? {
        Value::Bool(flag) => *flag,
        other => {
            return Err(Refusal::at("global_catalog", format!("has `global_catalog` {} instead of a boolean", describe(other))));
        }
    };
    for (index, name) in array(required(&root, "host_globals")?, "host_globals")?.iter().enumerate() {
        let name = string(name, &format!("host_globals[{index}]"))?;
        if with_catalog && catalog.global(name).is_none() {
            return Err(Refusal::at(
                &format!("host_globals[{index}]"),
                format!("binds host global `{name}` (`host_globals[{index}]`), which no namespace of the host's catalog declares"),
            ));
        }
        registry.declare_host_global(name.to_string()).map_err(refused)?;
    }
    if with_catalog {
        registry.register_global_catalog(catalog).map_err(refused)?;
    }
    registry.validate().map_err(refused)?;

    let unknown_verbs = match required(&root, "unknown_verbs")? {
        Value::String(policy) if policy == "reject" => UnknownVerbPolicy::Reject,
        Value::String(policy) if policy == "ignore" => UnknownVerbPolicy::Ignore,
        Value::Object(policy) => {
            reject_unknown(policy, &["ignore_unprovided"], "unknown_verbs")?;
            let verbs = array(required_in(policy, "ignore_unprovided", "unknown_verbs")?, "unknown_verbs.ignore_unprovided")?
                .iter()
                .enumerate()
                .map(|(index, verb)| string(verb, &format!("unknown_verbs.ignore_unprovided[{index}]")).map(str::to_string))
                .collect::<Result<Vec<String>, Refusal>>()?;
            UnknownVerbPolicy::IgnoreUnprovided(verbs.into())
        }
        other => {
            return Err(Refusal::at(
                "unknown_verbs",
                format!("has `unknown_verbs` {}; expected `reject`, `ignore`, or `{{ ignore_unprovided: [...] }}`", describe(other)),
            ));
        }
    };
    let effects: BTreeSet<String> = array(required(&root, "effects")?, "effects")?
        .iter()
        .enumerate()
        .map(|(index, name)| string(name, &format!("effects[{index}]")).map(effect_key))
        .collect::<Result<_, Refusal>>()?;
    let error_codes = error_codes(required(&root, "errors")?)?;

    Ok(HostLifecycleProfile {
        registry: Arc::new(registry),
        unknown_verbs,
        is_known_effect: Arc::new(move |name: &str| effects.contains(&effect_key(name))),
        error_codes: Arc::new(error_codes),
    })
}

/// A field whose explicit `null` means "none" and whose other values are
/// strings; absence is an error.
fn optional_string<'v>(entry: &'v Map<String, Value>, key: &str, owner: &str) -> Result<Option<&'v str>, Refusal> {
    match entry.get(key) {
        None => Err(Refusal::at(owner, format!("has no `{owner}.{key}` field (write `null` for none)"))),
        Some(Value::Null) => Ok(None),
        Some(value) => string(value, &format!("{owner}.{key}")).map(Some),
    }
}

/// The `errors` list: each entry's code with its detail field names, codes
/// nonempty, listed once, in sorted order.
fn error_codes(value: &Value) -> Result<BTreeMap<String, Vec<String>>, Refusal> {
    let mut codes = BTreeMap::new();
    let mut previous: Option<&str> = None;
    for (index, entry) in array(value, "errors")?.iter().enumerate() {
        let field = format!("errors[{index}]");
        let entry = object(entry, &field)?;
        reject_unknown(entry, ERROR_FIELDS, &field)?;
        let code = string(required_in(entry, "code", &field)?, &format!("{field}.code"))?;
        if code.is_empty() || previous.is_some_and(|previous| previous >= code) {
            return Err(Refusal::at(
                &format!("{field}.code"),
                format!("has `{field}.code` `{code}`, which is empty or not after the previous code in sorted order"),
            ));
        }
        previous = Some(code);
        let detail_field = format!("{field}.detail");
        let detail = array(required_in(entry, "detail", &field)?, &detail_field)?
            .iter()
            .enumerate()
            .map(|(at, name)| string(name, &format!("{detail_field}[{at}]")).map(str::to_string))
            .collect::<Result<Vec<String>, Refusal>>()?;
        codes.insert(code.to_string(), detail);
    }
    Ok(codes)
}

fn action_types(value: &Value, field: &str) -> Result<ActionTypes, Refusal> {
    let mut types = Vec::new();
    for (index, item) in array(value, field)?.iter().enumerate() {
        let name = string(item, &format!("{field}[{index}]"))?;
        let Some((action, _)) = ACTION_TYPES.iter().find(|(_, spelling)| *spelling == name) else {
            return Err(Refusal::at(
                &format!("{field}[{index}]"),
                format!("has `{field}[{index}]` `{name}`; expected communicate, expression, flow, or shell"),
            ));
        };
        types.push(*action);
    }
    Ok(ActionTypes::of(types))
}

fn binding_view(value: &Value, field: &str) -> Result<BindingView, Refusal> {
    let view = object(value, field)?;
    reject_unknown(view, VIEW_FIELDS, field)?;
    let scope = string(required_in(view, "scope", field)?, &format!("{field}.scope"))?;
    let mut builder = BindingView::builder(ScopeId::new(scope));
    let declarations_field = format!("{field}.declarations");
    for (index, declaration) in array(required_in(view, "declarations", field)?, &declarations_field)?.iter().enumerate() {
        let entry_field = format!("{declarations_field}[{index}]");
        let declaration = object(declaration, &entry_field)?;
        reject_unknown(declaration, DECLARATION_FIELDS, &entry_field)?;
        let root = string(required_in(declaration, "root", &entry_field)?, &format!("{entry_field}.root"))?;
        let description =
            string(required_in(declaration, "description", &entry_field)?, &format!("{entry_field}.description"))?;
        let availability_field = format!("{entry_field}.availability");
        let availability = match required_in(declaration, "availability", &entry_field)? {
            Value::String(text) if text == "available" => Availability::Available,
            Value::String(text) if text == "execution-dependent" => Availability::ExecutionDependent,
            Value::Object(unavailable) => {
                reject_unknown(unavailable, &["unavailable"], &availability_field)?;
                let reason_field = format!("{availability_field}.unavailable");
                let reason = object(required_in(unavailable, "unavailable", &availability_field)?, &reason_field)?;
                reject_unknown(reason, REASON_FIELDS, &reason_field)?;
                let code = string(required_in(reason, "code", &reason_field)?, &format!("{reason_field}.code"))?;
                let parameters = object(required_in(reason, "parameters", &reason_field)?, &format!("{reason_field}.parameters"))?;
                let mut built = UnavailabilityReason::new(code);
                for (key, value) in parameters {
                    built = built.with_parameter(key.clone(), value.clone());
                }
                Availability::Unavailable(built)
            }
            other => {
                return Err(Refusal::at(
                    &availability_field,
                    format!(
                        "has `{availability_field}` {}; expected `available`, `execution-dependent`, or `{{ unavailable: … }}`",
                        describe(other)
                    ),
                ));
            }
        };
        builder = builder.declare(root, description, availability);
    }
    builder.build().map_err(|error| Refusal::at(field, format!("has `{field}` that does not build: {error}")))
}

#[cfg(test)]
mod tests;
