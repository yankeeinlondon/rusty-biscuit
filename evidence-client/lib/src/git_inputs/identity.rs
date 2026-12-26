//! The gate-input identity itself, and the input closure a cell's identity
//! covers.

use std::collections::{BTreeMap, BTreeSet};

use super::just::{parse_just_recipes, py_isspace, py_strip};
use super::ls_tree::{Listing, ls_tree};
use super::policy::{gate_global_inputs, planner_gate_of, policy};
use super::{GitObjects, ObjectId, just_recipe_closure};
use crate::error::EvidenceError;

/// Paths per listing, as in `local_evidence.py`. A batch Git would refuse is
/// listed again path by path, so one refused path drops only itself; the
/// batch size is otherwise invisible except through the final-line trimming
/// described on [`gate_input_identity`].
pub const LS_TREE_BATCH: usize = 64;

/// Why an identity could not be computed. Never a mismatch: the cell's
/// equivalence is simply unproved and the work stays scheduled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unproved {
    /// A commit, tree, or Just-file blob the identity reads is not available.
    MissingObject(ObjectId),
    /// A Just file is not UTF-8. The Python identity cannot read one either
    /// (it raises), so no identity exists to agree with.
    UndecodableJustSource(String),
}

/// A computed identity, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputIdentity {
    /// 64 lowercase hex digits, equal to `local_evidence.gate_input_identity`.
    Proved(String),
    Unproved(Unproved),
}

/// The identity of `paths` at `commit`, plus the Just recipes `gate` executes
/// there when a gate is named.
///
/// SHA-256 over the UTF-8 of `"\n".join(sorted(set(lines)) + just_entries)`,
/// where `lines` are the `git ls-tree -r --full-tree` lines of every input
/// ([`ls_tree`]) and `just_entries` come from [`just_gate_inputs`]. Two
/// commits agree exactly when Git says the inputs' content, modes, and
/// types agree; a path absent at `commit` contributes nothing.
///
/// One byte-level quirk is kept: the Python strips the whitespace around each
/// listing's output, so the last line of each batch loses any trailing spaces
/// of its path.
///
/// # Errors
///
/// Only when `git` itself cannot answer. Missing objects are
/// [`InputIdentity::Unproved`].
pub async fn gate_input_identity(
    git: &dyn GitObjects,
    commit: &ObjectId,
    paths: &[String],
    gate: Option<&str>,
) -> Result<InputIdentity, EvidenceError> {
    let wanted: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .filter(|path| !path.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut lines = BTreeSet::new();
    for batch in wanted.chunks(LS_TREE_BATCH) {
        let listings = match ls_tree(git, commit, batch).await? {
            Some(listing) => vec![listing],
            None => {
                let mut singles = Vec::new();
                for path in batch {
                    singles.extend(ls_tree(git, commit, &[path]).await?);
                }
                singles
            }
        };
        for listing in listings {
            match listing {
                Listing::MissingObject(id) => {
                    return Ok(InputIdentity::Unproved(Unproved::MissingObject(id)));
                }
                Listing::Lines(mut listed) => {
                    if let Some(last) = listed.last_mut() {
                        last.truncate(last.trim_end_matches(py_isspace).len());
                    }
                    lines.extend(listed);
                }
            }
        }
    }
    let mut ordered: Vec<String> = lines.into_iter().collect();
    if let Some(gate) = gate {
        match just_gate_inputs(git, commit, gate).await? {
            Ok(entries) => ordered.extend(entries),
            Err(unproved) => return Ok(InputIdentity::Unproved(unproved)),
        }
    }
    Ok(InputIdentity::Proved(biscuit_hash::sha256_hash_bytes(ordered.join("\n").as_bytes())))
}

/// The root `justfile` and the `just/*.just` modules at `commit`, path to
/// text (surrounding whitespace stripped). A file absent at `commit`, a
/// submodule, and a name Git would have to quote are left out, as the Python
/// leaves them out.
///
/// The inner `Err` is a missing object or a non-UTF-8 Just file.
pub async fn just_sources_at(
    git: &dyn GitObjects,
    commit: &ObjectId,
) -> Result<Result<BTreeMap<String, String>, Unproved>, EvidenceError> {
    let lines = match ls_tree(git, commit, &["justfile", "just"]).await? {
        Some(Listing::Lines(lines)) => lines,
        Some(Listing::MissingObject(id)) => return Ok(Err(Unproved::MissingObject(id))),
        None => return Ok(Ok(BTreeMap::new())),
    };
    let mut sources = BTreeMap::new();
    for line in lines {
        let Some((meta, path)) = line.split_once('\t') else { continue };
        let is_module = path.starts_with("just/") && path.ends_with(".just") && path.matches('/').count() == 1;
        if (path != "justfile" && !is_module) || py_strip(path) != path {
            continue;
        }
        let mut fields = meta.split(' ');
        let (Some(_mode), Some("blob"), Some(id)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let id = ObjectId(id.to_owned());
        let Some(bytes) = git.blob(&id).await? else {
            return Ok(Err(Unproved::MissingObject(id)));
        };
        let Ok(text) = String::from_utf8(bytes) else {
            return Ok(Err(Unproved::UndecodableJustSource(path.to_owned())));
        };
        sources.insert(path.to_owned(), py_strip(&text).to_owned());
    }
    Ok(Ok(sources))
}

/// The Just text that decides what `gate` executes at `commit`: every line
/// outside a recipe, as `"<path>: <line>"` in file order, then the recipes
/// reachable from the gate's CI entry recipes, as `"<recipe>: <line>"` in
/// recipe-name order with each recipe's lines in their own order.
///
/// Later files win a recipe defined twice; files are read in path order, so
/// the root `justfile` follows every `just/` module.
pub async fn just_gate_inputs(
    git: &dyn GitObjects,
    commit: &ObjectId,
    gate: &str,
) -> Result<Result<Vec<String>, Unproved>, EvidenceError> {
    // The entries are a pure function of the Just files' blobs and the
    // planner gate, and an import or evaluation asks for them once per cell
    // and commit: parsing some 7,000 lines each time dominated both. The
    // listing names every blob by ID, so it is the cache key.
    let listing = match ls_tree(git, commit, &["justfile", "just"]).await? {
        Some(Listing::Lines(lines)) => lines.join("\n"),
        Some(Listing::MissingObject(id)) => return Ok(Err(Unproved::MissingObject(id))),
        None => String::new(),
    };
    let key = (listing, planner_gate_of(gate).to_owned());
    if let Some(entries) = gate_entry_cache().lock().expect("the Just entry cache is never poisoned").get(&key) {
        return Ok(Ok(entries.clone()));
    }
    let sources = match just_sources_at(git, commit).await? {
        Ok(sources) => sources,
        Err(unproved) => return Ok(Err(unproved)),
    };
    let entries = gate_entries(&sources, gate);
    let mut cache = gate_entry_cache().lock().expect("the Just entry cache is never poisoned");
    if cache.len() >= GATE_ENTRY_CACHE_LIMIT {
        cache.clear();
    }
    cache.insert(key, entries.clone());
    Ok(Ok(entries))
}

/// Distinct Just-source sets the cache holds before it starts over; one
/// process rarely reads more than a few revisions' worth.
const GATE_ENTRY_CACHE_LIMIT: usize = 64;

type GateEntryCache = std::sync::Mutex<std::collections::HashMap<(String, String), Vec<String>>>;

fn gate_entry_cache() -> &'static GateEntryCache {
    static CACHE: std::sync::OnceLock<GateEntryCache> = std::sync::OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn gate_entries(sources: &BTreeMap<String, String>, gate: &str) -> Vec<String> {
    let mut recipes = BTreeMap::new();
    let mut entries = Vec::new();
    for (path, text) in sources {
        let (parsed, other) = parse_just_recipes(text);
        recipes.extend(parsed);
        entries.extend(other.into_iter().map(|line| format!("{path}: {line}")));
    }
    let policy = policy();
    let mut roots = policy.ci_recipes_all_gates.clone();
    if let Some(by_gate) = policy.ci_recipes_by_gate.get(planner_gate_of(gate)) {
        roots.extend(by_gate.iter().cloned());
    }
    for name in just_recipe_closure(&recipes, &roots) {
        if let Some(recipe) = recipes.get(&name) {
            entries.extend(recipe.lines.iter().map(|line| format!("{name}: {line}")));
        }
    }
    entries
}

/// One package of a resolved plan, reduced to what the input closure needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageClosure {
    pub package: String,
    /// The plan's declared build closure; `None` when the plan declares none.
    pub input_paths: Option<Vec<String>>,
}

/// Every path a cell's identity covers: the package's declared closure, then
/// [`gate_global_inputs`], in that order and without deduplication.
///
/// `None` when the plan does not list `package` or declares no (or an empty)
/// closure for it: no older observation can be proven equivalent, so only
/// exact-tree reuse remains. The first entry naming `package` decides.
pub fn cell_input_paths(packages: &[PackageClosure], package: &str, gate: &str) -> Option<Vec<String>> {
    let entry = packages.iter().find(|entry| entry.package == package)?;
    let declared = entry.input_paths.as_ref().filter(|paths| !paths.is_empty())?;
    Some(declared.iter().cloned().chain(gate_global_inputs(gate)).collect())
}
