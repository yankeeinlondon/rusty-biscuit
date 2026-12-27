//! What a change to Just files did to the recipes that select work.
//!
//! Two selections read a Just file for what it runs rather than for its text:
//! an owner trigger ([`tables::SUITE_OWNER_RECIPES`]) and a test declared in
//! `[package.metadata.ci.tests] just-recipes`. Each names recipes, and a
//! change matters to it only when what those recipes execute differs between
//! the two sides ([`evidence_client::git_inputs::just::resolve`]). Whatever
//! cannot be compared counts as changed. The rules are described in
//! `docs/cicd/test-inputs.md`.

use std::collections::{BTreeMap, BTreeSet};

use evidence_client::git_inputs::just::{Closure, JustGraph, resolve};
use evidence_client::git_inputs::read_now;
use evidence_client::git_inputs::routes::GitTreeView;
use evidence_client::plan_contract::selectors::Selector;

use super::scan::{Reference, Target, l1_tests};
use super::{InputReader, suffix};
use crate::doc::{Json, Object, ObjectExt, key_text};
use crate::error::{PlanError, Result};
use crate::tables;

/// One `just-recipes` entry: `test` of `package`'s test target `binary`
/// examines only `recipes` of the Just file `path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub package: String,
    pub path: String,
    pub binary: String,
    pub test: String,
    pub recipes: Vec<String>,
}

/// What a change to Just files means to the selections that name recipes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecipeChanges {
    /// Owner-trigger paths whose registered recipes run the same on both
    /// sides, so that the change selects no owner.
    pub settled_owners: BTreeSet<String>,
    /// `(path, package, unit)`: a test's reads of `path` that the change
    /// cannot affect.
    pub settled_reads: BTreeSet<(String, String, Selector)>,
    /// The tests a changed recipe selects, whether or not their source names
    /// the changed file.
    pub readers: Vec<Reference>,
    /// What was decided, and why a comparison was given up.
    pub notes: Vec<String>,
}

/// Whether `path` is spelled as a Just file: `justfile` in any case, with or
/// without a leading dot, or a `.just` file.
pub fn is_just_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let lower = name.to_lowercase();
    lower == "justfile" || lower == ".justfile" || suffix(&lower) == Some(".just")
}

/// Every declaration of the workspace, in policy order. `policy` is package
/// name to its CI policy record; a non-gating package's are left out.
///
/// # Errors
///
/// A record whose `just_recipes` does not have the shape
/// [`crate::policy::validate_just_recipes`] admits.
pub fn declared_just_recipes(policy: &Object) -> Result<Vec<Declaration>> {
    let mut declared = Vec::new();
    for (name, record) in policy.iter() {
        let package = key_text(name);
        let Some(entries) = record.as_object().and_then(|record| record.get("just_recipes")) else { continue };
        let malformed = || PlanError::runtime(format!("{package}: malformed just_recipes"));
        for entry in entries.as_array().ok_or_else(malformed)? {
            let entry = entry.as_object().ok_or_else(malformed)?;
            let text = |field: &str| entry.str_of(field).map(str::to_owned).ok_or_else(malformed);
            declared.push(Declaration {
                package: package.clone(),
                path: text("path")?,
                binary: text("binary")?,
                test: text("test")?,
                recipes: entry.strings_of("recipes").ok_or_else(malformed)?,
            });
        }
    }
    Ok(declared)
}

/// What the workspace at the head says about declarations.
pub struct Readers<'a> {
    pub declarations: &'a [Declaration],
    pub targets: &'a [Target],
    pub reader: &'a dyn InputReader,
    /// Packages whose L1 tier includes `slow_` tests.
    pub include_slow: &'a BTreeSet<String>,
}

impl Readers<'_> {
    /// The unit a declaration selects, and why it is wider than the declared
    /// test when it is. `None` when no L1 cell could run it.
    fn unit(&self, declaration: &Declaration) -> Result<(Option<Selector>, Option<String>)> {
        let Declaration { package, binary, test, .. } = declaration;
        let target = self
            .targets
            .iter()
            .find(|target| target.kind == "test" && target.package == *package && target.name == *binary);
        let Some(target) = target else {
            return Ok((None, Some(format!("{package} has no test binary `{binary}`"))));
        };
        if !target.built_for_l1 {
            return Ok((None, Some(format!("CI does not build the test binary `{binary}` of {package}"))));
        }
        let tests = l1_tests(target, self.reader, self.include_slow.contains(package))?;
        if tests.contains(test) {
            return Ok((Some(Selector::exact(target.binary_id(), test)), None));
        }
        let why = format!("`{binary}` of {package} has no L1 test `{test}`");
        Ok(((!tests.is_empty()).then(|| Selector::binary(target.binary_id())), Some(why)))
    }
}

/// A reference standing for `declaration`'s reading of `path`.
fn reference(declaration: &Declaration, path: &str, unit: Selector) -> Reference {
    Reference {
        path: path.to_owned(),
        package: declaration.package.clone(),
        source: declaration.binary.clone(),
        line: 0,
        embedded: false,
        product: false,
        unit: Some(unit),
    }
}

/// What `changed` (normalized paths) means when the two sides cannot be
/// compared: every owner trigger stands, and every declared test may read any
/// changed Just file, since what its own file imports is not known.
///
/// # Errors
///
/// As [`l1_tests`].
pub fn uncompared(changed: &BTreeSet<String>, readers: &Readers<'_>) -> Result<RecipeChanges> {
    let mut changes = RecipeChanges::default();
    for path in changed.iter().filter(|path| is_just_file(path)) {
        for declaration in readers.declarations {
            let (unit, _) = readers.unit(declaration)?;
            changes.readers.extend(unit.map(|unit| reference(declaration, path, unit)));
        }
    }
    Ok(changes)
}

/// Compare what the named recipes execute in `base` and `head`, for the
/// Just files among `changed` (normalized paths). `None` when either side
/// lacks a file the comparison reads.
///
/// # Errors
///
/// When the repository behind a side cannot answer, or as [`l1_tests`].
pub fn compare(
    changed: &BTreeSet<String>,
    base: &GitTreeView<'_>,
    head: &GitTreeView<'_>,
    readers: &Readers<'_>,
) -> Result<Option<RecipeChanges>> {
    let mut sides = Sides { base, head, graphs: BTreeMap::new() };
    let mut changes = RecipeChanges::default();
    for (path, root, recipes) in tables::SUITE_OWNER_RECIPES {
        if !changed.contains(*path) {
            continue;
        }
        let Some((_, difference)) = sides.compare(root, recipes)? else { return Ok(None) };
        let named = recipes.join("`, `");
        match difference {
            None => {
                changes.settled_owners.insert((*path).to_owned());
                changes.notes.push(format!("{path} changed, but not what `{named}` runs, so it selects no owner"));
            }
            Some(why) => changes.notes.push(format!("{path} selects its owner: {why}")),
        }
    }
    for declaration in readers.declarations {
        let Declaration { package, path, test, recipes, .. } = declaration;
        let recipes: Vec<&str> = recipes.iter().map(String::as_str).collect();
        let Some((files, difference)) = sides.compare(path, &recipes)? else { return Ok(None) };
        let touched: Vec<&String> = changed.iter().filter(|changed| *changed == path || files.contains(*changed)).collect();
        if touched.is_empty() {
            if !files.contains(path) {
                changes.notes.push(format!("{path} is not a file, so the declaration of `{test}` of {package} is stale"));
            }
            continue;
        }
        let (unit, stale) = readers.unit(declaration)?;
        let why = stale.clone().or(difference);
        let Some(why) = why else {
            changes.settled_reads.extend(unit.map(|unit| (path.clone(), package.clone(), unit)));
            continue;
        };
        let selects = match (&stale, &unit) {
            (Some(_), None) => "selects only the tests found to read it",
            _ => "is a changed input",
        };
        changes.notes.push(format!("{path} {selects} for the declared test `{test}` of {package}: {why}"));
        if let Some(unit) = unit {
            changes.readers.extend(touched.into_iter().map(|path| reference(declaration, path, unit.clone())));
        }
    }
    Ok(Some(changes))
}

/// Both sides of a change, and each root Just file read from them.
struct Sides<'a> {
    base: &'a GitTreeView<'a>,
    head: &'a GitTreeView<'a>,
    graphs: BTreeMap<String, Option<(JustGraph, JustGraph)>>,
}

impl Sides<'_> {
    /// The files `root` read on either side, and how what `recipes` run
    /// differs. `None` when a file is not available.
    #[allow(clippy::type_complexity)]
    fn compare(&mut self, root: &str, recipes: &[&str]) -> Result<Option<(BTreeSet<String>, Option<String>)>> {
        if !self.graphs.contains_key(root) {
            let load = |tree: &GitTreeView<'_>| {
                read_now(JustGraph::load(tree, root)).map_err(|error| PlanError::runtime(error.to_string()))
            };
            let graphs = load(self.base)?.ok().zip(load(self.head)?.ok());
            self.graphs.insert(root.to_owned(), graphs);
        }
        let Some((base, head)) = &self.graphs[root] else { return Ok(None) };
        let files = base.files().keys().chain(head.files().keys()).cloned().collect();
        let named = recipes.join("`, `");
        let difference = match (resolve(base, recipes), resolve(head, recipes)) {
            (Closure::Refined(before), Closure::Refined(after)) => {
                (before != after).then(|| format!("what `{named}` runs changed"))
            }
            (_, Closure::Whole { reason, .. }) => Some(format!("what `{named}` runs is not known: {reason}")),
            (Closure::Whole { reason, .. }, _) => Some(format!("what `{named}` ran before is not known: {reason}")),
        };
        Ok(Some((files, difference)))
    }
}

/// The members a `just-recipes` entry must have, all of them and no others.
pub const DECLARATION_FIELDS: &[&str] = &["binary", "path", "recipes", "test"];

/// Every defect of a `just-recipes` value, each naming its entry.
pub(crate) fn declaration_problems(value: &Json) -> Vec<String> {
    let Some(entries) = value.as_array() else { return vec!["must be a list of tables".to_owned()] };
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, entry) in entries.iter().enumerate() {
        let at = format!("entry {index}");
        let Some(entry) = entry.as_object() else {
            problems.push(format!("{at} must be a table"));
            continue;
        };
        for (field, _) in entry.iter().filter(|(field, _)| !DECLARATION_FIELDS.contains(&key_text(field).as_str())) {
            problems.push(format!("{at} has unknown field '{}'", key_text(field)));
        }
        for field in ["path", "binary", "test"] {
            if !entry.str_of(field).is_some_and(|text| !text.is_empty() && text.trim() == text) {
                problems.push(format!("{at} field '{field}' must be a non-empty string"));
            }
        }
        if let Some(path) = entry.str_of("path").filter(|path| !path.is_empty())
            && !(crate::maintenance::is_canonical_path(path) && is_just_file(path))
        {
            problems.push(format!("{at} field 'path' must be the canonical repository path of a Just file, not {path:?}"));
        }
        match entry.get("recipes").and_then(Json::as_array) {
            None => problems.push(format!("{at} field 'recipes' must be a list of recipe names")),
            Some([]) => problems.push(format!("{at} field 'recipes' names no recipe")),
            Some(recipes) => {
                let mut names = BTreeSet::new();
                for (position, recipe) in recipes.iter().enumerate() {
                    match recipe.as_str().filter(|name| !name.is_empty() && name.trim() == *name) {
                        None => problems.push(format!("{at} field 'recipes' item {position} must be a recipe name")),
                        Some(name) if !names.insert(name) => {
                            problems.push(format!("{at} field 'recipes' names '{name}' twice"));
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        let key = (entry.str_of("path"), entry.str_of("binary"), entry.str_of("test"));
        if key.0.is_some() && !seen.insert(key) {
            problems.push(format!("{at} repeats an earlier entry's path, binary, and test"));
        }
    }
    problems
}
