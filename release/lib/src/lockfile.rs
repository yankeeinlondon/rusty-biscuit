use std::collections::{BTreeMap, BTreeSet};

use semver::Version;
use toml::{Table, Value};

use crate::{Package, Violation};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Identity {
    name: String,
    version: Version,
    source: Option<String>,
}

#[derive(Debug, PartialEq)]
struct Graph {
    fields: Table,
    nodes: BTreeMap<Identity, (Table, BTreeSet<Identity>)>,
}

pub fn verify(before: &str, after: &str, bumps: &[Package]) -> Result<(), Violation> {
    let before = graph(before, bumps)?;
    let after = graph(after, &[])?;
    if before != after {
        return Err(error("resolution graph or lockfile metadata changed"));
    }
    for bump in bumps {
        let id = Identity { name: bump.name.clone(), version: bump.to.clone(), source: None };
        if !after.nodes.contains_key(&id) {
            return Err(error(format!("missing local lock entry for {} {}", bump.name, bump.to)));
        }
    }
    Ok(())
}

fn graph(input: &str, bumps: &[Package]) -> Result<Graph, Violation> {
    let mut fields = input.parse::<Table>().map_err(|err| error(err.to_string()))?;
    if fields.get("version").and_then(Value::as_integer).filter(|number| *number > 0).is_none() {
        return Err(error("version must be a positive integer"));
    }
    let Some(Value::Array(packages)) = fields.remove("package") else {
        return Err(error("package must be an array of tables"));
    };
    let mut entries = BTreeMap::new();
    for entry in packages {
        let Value::Table(mut entry) = entry else { return Err(error("package entry must be a table")); };
        let id = Identity {
            name: take_text(&mut entry, "name")?,
            version: take_text(&mut entry, "version")?.parse()
                .map_err(|err: semver::Error| error(err.to_string()))?,
            source: if entry.contains_key("source") { Some(take_text(&mut entry, "source")?) } else { None },
        };
        if entries.insert(id.clone(), entry).is_some() {
            return Err(error(format!("duplicate package identity {id:?}")));
        }
    }
    let substitutions: BTreeMap<_, _> = bumps.iter().map(|bump| {
        let old = Identity { name: bump.name.clone(), version: bump.from.clone(), source: None };
        let new = Identity { version: bump.to.clone(), ..old.clone() };
        (old, new)
    }).collect();
    for old in substitutions.keys() {
        if !entries.contains_key(old) {
            return Err(error(format!("missing local lock entry {old:?}")));
        }
    }
    let identities: Vec<_> = entries.keys().cloned().collect();
    let mut by_name = BTreeMap::<_, Vec<_>>::new();
    for id in &identities {
        by_name.entry(id.name.as_str()).or_default().push(id);
    }
    let substitute = |id: &Identity| substitutions.get(id).unwrap_or(id).clone();
    let mut nodes = BTreeMap::new();
    for (id, mut fields) in entries {
        let edges = match fields.remove("dependencies") {
            None => vec![],
            Some(Value::Array(edges)) => edges,
            _ => return Err(error(format!("invalid dependency list in {id:?}"))),
        };
        let mut resolved = BTreeSet::new();
        for edge in edges {
            let edge = edge.as_str().ok_or_else(|| error("dependency must be a string"))?;
            let mut parts = edge.splitn(3, ' ');
            let name = parts.next().expect("split always returns the initial fragment");
            let version = parts.next();
            let source = parts.next();
            let mut candidates = by_name.get(name).into_iter().flatten().copied().filter(|candidate| {
                version.is_none_or(|v| candidate.version.to_string() == v)
                    && source.is_none_or(|s| s.strip_prefix('(').and_then(|s| s.strip_suffix(')')) == candidate.source.as_deref() && candidate.source.is_some())
            });
            let target = candidates.next().ok_or_else(|| error(format!("unresolved dependency {edge:?} in {id:?}")))?;
            if candidates.next().is_some() || !resolved.insert(substitute(target)) {
                return Err(error(format!("ambiguous or duplicate dependency {edge:?} in {id:?}")));
            }
        }
        if nodes.insert(substitute(&id), (fields, resolved)).is_some() {
            return Err(error("version substitution creates a duplicate identity"));
        }
    }
    Ok(Graph { fields, nodes })
}

fn take_text(table: &mut Table, key: &str) -> Result<String, Violation> {
    match table.remove(key) {
        Some(Value::String(text)) if !text.is_empty() => Ok(text),
        _ => Err(error(format!("package.{key} must be a nonempty string"))),
    }
}

fn error(detail: impl Into<String>) -> Violation {
    Violation::new("Cargo.lock", "lockfile-change", detail)
}
