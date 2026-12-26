//! Which declaring file supplies a default that union arms declare
//! differently.
//!
//! A relative `file` default names the entry beside the file that declared
//! it. Where arms declare one value path from different files, the path alone
//! cannot say which, so each declaration keeps the schema of its arm and the
//! completed value chooses.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::{DEFAULT_FILES_ITEM, DefaultFiles, default_segments_rank};

/// The property a guard of a single union member is lowered under.
pub(super) const GUARD_KEY: &str = "arm";

/// The union arm a declaration belongs to, as a test of the completed value.
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultGuard {
    /// How many segments of the default's value path lead to the union value.
    depth: usize,
    /// The arm's lowered schema, self-contained.
    schema: Arc<Value>,
    /// Whether `schema` judges `{ "arm": value }` rather than the value.
    wrapped: bool,
}

/// One declaration of a contested default.
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultSite {
    /// The declaring file; `None` for the document's own inline `$schema`.
    pub file: Option<PathBuf>,
    /// The arms this declaration sits on; all must accept.
    guards: Vec<DefaultGuard>,
}

/// The value paths (keyed as [`DefaultFiles`] is) that union arms default
/// from different files, each with its declarations in arm order.
pub type ContestedDefaults = BTreeMap<Vec<String>, Vec<DefaultSite>>;

/// The declaring file of the contested default at `path` of `instance`, the
/// completed value: that of the first declaration whose arms accept it, so
/// arms the value cannot tell apart keep arm order, else (the value matches
/// an arm declaring no default here, or none) the first declaration's. The
/// outer `None` means the path is not contested; the inner one, the
/// document's own declaration.
#[must_use]
pub fn contested_default_at(contested: &ContestedDefaults, path: &[String], instance: &Value) -> Option<Option<PathBuf>> {
    let sites = contested.get(path).or_else(|| {
        contested
            .iter()
            .filter_map(|(key, sites)| default_segments_rank(key, path).map(|rank| (rank, sites)))
            .min_by(|(left, _), (right, _)| left.cmp(right))
            .map(|(_, sites)| sites)
    })?;
    let chosen = sites.iter().find(|site| site.guards.iter().all(|guard| guard.accepts(path, instance)));
    chosen.or_else(|| sites.first()).map(|site| site.file.clone())
}

impl DefaultGuard {
    fn accepts(&self, path: &[String], instance: &Value) -> bool {
        let value = path.iter().take(self.depth).try_fold(instance, |node, step| match node {
            Value::Array(items) => items.get(step.parse::<usize>().ok()?),
            _ => node.get(step),
        });
        let Some(value) = value else { return false };
        let content = crate::validate::schema_content_hash(&self.schema);
        let Ok(validator) = crate::validate::SHARED_VALIDATOR_CACHE.structural_validator_hashed(&self.schema, content) else {
            return false;
        };
        if self.wrapped { validator.is_valid(&json!({ GUARD_KEY: value })) } else { validator.is_valid(value) }
    }
}

/// A default found while walking one declaration, relative to the value the
/// walk started at.
#[derive(Debug, Clone)]
pub(super) struct Found {
    pub(super) path: Vec<String>,
    pub(super) site: DefaultSite,
}

impl Found {
    pub(super) fn declared(file: Option<PathBuf>) -> Self {
        Self { path: Vec::new(), site: DefaultSite { file, guards: Vec::new() } }
    }

    /// The same declaration seen from the parent, one `segment` up.
    pub(super) fn under(mut self, segment: &str) -> Self {
        self.path.insert(0, segment.to_string());
        for guard in &mut self.site.guards {
            guard.depth += 1;
        }
        self
    }
}

/// The paths `arms` (each arm's declarations) declare from differing files.
pub(super) fn contested_paths(arms: &[Vec<Found>]) -> Vec<Vec<String>> {
    // Every property of every schema a process prepares comes through here, and
    // nearly all have one arm or one declaring file, so the table is built only
    // for arms that can differ.
    let mut sites = arms.iter().flatten().map(|found| &found.site.file);
    let first = sites.next();
    if arms.len() < 2 || sites.all(|file| Some(file) == first) {
        return Vec::new();
    }
    let mut files: BTreeMap<&Vec<String>, (usize, &Option<PathBuf>, bool)> = BTreeMap::new();
    for (index, found) in arms.iter().enumerate() {
        for Found { path, site } in found {
            let entry = files.entry(path).or_insert((index, &site.file, false));
            entry.2 |= entry.0 != index && entry.1 != &site.file;
        }
    }
    files.into_iter().filter(|(_, (.., differs))| *differs).map(|(path, _)| path.clone()).collect()
}

/// Marks every declaration of a `contested` path in `found` as belonging to
/// the arm `schema` judges.
pub(super) fn guard_arm(found: &mut [Found], contested: &[Vec<String>], schema: &Arc<Value>, wrapped: bool) {
    for declaration in found.iter_mut().filter(|declaration| contested.contains(&declaration.path)) {
        declaration.site.guards.push(DefaultGuard { depth: 0, schema: Arc::clone(schema), wrapped });
    }
}

/// Splits `found` into the one-file table (the first file per path, `own`
/// left out) and the contested paths' declarations.
pub(super) fn tables(found: Vec<Found>, own: Option<&std::path::Path>) -> (DefaultFiles, ContestedDefaults) {
    let mut all = ContestedDefaults::new();
    for Found { path, site } in found {
        let sites = all.entry(path).or_default();
        if !sites.contains(&site) {
            sites.push(site);
        }
    }
    let mut files = DefaultFiles::new();
    for (path, sites) in &all {
        if let Some(file) = sites.iter().filter_map(|site| site.file.as_ref()).find(|file| Some(file.as_path()) != own) {
            files.insert(path.clone(), file.clone());
        }
    }
    all.retain(|_, sites| sites.iter().any(|site| !site.guards.is_empty()) && sites.iter().any(|site| site.file != sites[0].file));
    (files, all)
}

/// One root-union arm's declarations, to be joined with its siblings'.
pub(super) struct RootArm {
    /// The file whose text the arm's own defaults are in.
    pub(super) own: Option<PathBuf>,
    /// The arm's imported defaults.
    pub(super) files: DefaultFiles,
    /// The arm's own contested defaults.
    pub(super) contested: ContestedDefaults,
}

/// The default tables of a root union whose lowered arms are `lowered`
/// (parallel to `arms`), sharing `definitions`; `own` is the file the union
/// is written in.
pub(super) fn join_root_union(
    arms: Vec<RootArm>,
    lowered: &[Value],
    definitions: &Map<String, Value>,
    own: Option<&std::path::Path>,
) -> (DefaultFiles, ContestedDefaults) {
    let mut per_arm: Vec<Vec<Found>> = arms
        .into_iter()
        .zip(lowered)
        .map(|(arm, schema)| {
            let mut paths = Vec::new();
            default_paths(schema, schema, definitions, &mut Vec::new(), &mut Vec::new(), &mut paths);
            paths.extend(arm.files.keys().cloned());
            paths.sort();
            paths.dedup();
            let mut found = Vec::new();
            for path in paths {
                match arm.contested.get(&path) {
                    Some(sites) => found.extend(sites.iter().map(|site| Found { path: path.clone(), site: site.clone() })),
                    None => {
                        let file = arm.files.get(&path).cloned().or_else(|| arm.own.clone());
                        found.push(Found { site: DefaultSite { file, guards: Vec::new() }, path });
                    }
                }
            }
            found
        })
        .collect();
    let contested = contested_paths(&per_arm);
    if !contested.is_empty() {
        for (found, schema) in per_arm.iter_mut().zip(lowered) {
            let mut schema = schema.clone();
            if let Some(map) = schema.as_object_mut()
                && !definitions.is_empty()
            {
                let mut all = definitions.clone();
                all.extend(map.get("$defs").and_then(Value::as_object).cloned().unwrap_or_default());
                map.insert("$defs".into(), Value::Object(all));
            }
            guard_arm(found, &contested, &Arc::new(schema), false);
        }
    }
    tables(per_arm.into_iter().flatten().collect(), own)
}

/// Appends the value paths at or below `node` that declare a `default`.
fn default_paths<'a>(
    node: &'a Value,
    arm: &'a Value,
    definitions: &'a Map<String, Value>,
    path: &mut Vec<String>,
    entered: &mut Vec<&'a str>,
    out: &mut Vec<Vec<String>>,
) {
    let Some(map) = node.as_object() else { return };
    if map.contains_key("default") {
        out.push(path.clone());
    }
    if let Some(reference) = map.get("$ref").and_then(Value::as_str)
        && !entered.contains(&reference)
        && let Some(name) = reference.strip_prefix("#/$defs/")
    {
        let name = name.replace("~1", "/").replace("~0", "~");
        if let Some(target) = arm.get("$defs").and_then(|local| local.get(&name)).or_else(|| definitions.get(&name)) {
            entered.push(reference);
            default_paths(target, arm, definitions, path, entered, out);
            entered.pop();
        }
    }
    for combinator in ["anyOf", "oneOf", "allOf"] {
        for member in map.get(combinator).and_then(Value::as_array).into_iter().flatten() {
            default_paths(member, arm, definitions, path, entered, out);
        }
    }
    let mut child = |segment: String, node: &'a Value| {
        path.push(segment);
        default_paths(node, arm, definitions, path, entered, out);
        path.pop();
    };
    let properties = map.get("properties").and_then(Value::as_object);
    for (name, member) in properties.into_iter().flatten() {
        child(name.clone(), member);
    }
    for (pattern, member) in map.get("patternProperties").and_then(Value::as_object).into_iter().flatten() {
        child(format!("<pattern::{pattern}>"), member);
    }
    if let Some(rest) = map.get("additionalProperties").filter(|rest| rest.is_object()) {
        let names: Vec<&str> = properties.into_iter().flat_map(Map::keys).map(String::as_str).collect();
        child(format!("<string::{}>", crate::simplified::convert::catch_all_key_pattern(&names)), rest);
    }
    if let Some(items) = map.get("items") {
        child(DEFAULT_FILES_ITEM.to_string(), items);
    }
    for (index, item) in map.get("prefixItems").and_then(Value::as_array).into_iter().flatten().enumerate() {
        child(index.to_string(), item);
    }
}
