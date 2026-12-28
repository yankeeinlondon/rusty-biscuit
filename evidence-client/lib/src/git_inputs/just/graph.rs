//! A root Just file with its imports and modules, as one commit has them.

use std::collections::{BTreeMap, BTreeSet};

use super::model::{Alias, Assignment, Function, Inclusion, Item, Problem, Recipe, Setting};
use super::parse::parse;
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::git_inputs::routes::{GitTreeView, TreeRead, join, parent};

/// The file names `just` searches for, compared without case.
const ROOT_NAMES: &[&str] = &["justfile", ".justfile"];

/// The attributes that enable an item only on some operating systems.
const PLATFORMS: &[&str] =
    &["android", "dragonfly", "freebsd", "linux", "macos", "netbsd", "openbsd", "unix", "windows"];

/// The definition a name has once overrides are resolved.
#[derive(Debug, Clone)]
pub(super) struct Defined<T> {
    pub value: T,
    depth: usize,
    /// Enabled only on some operating systems.
    conditional: bool,
    /// Another definition takes its place on some operating systems.
    pub ambiguous: bool,
}

/// Add a definition from a file `depth` imports deep, in `just`'s order: it
/// replaces an earlier one unless it is deeper. False when `just` refuses the
/// second definition.
fn define<T>(
    names: &mut BTreeMap<String, Defined<T>>,
    name: &str,
    value: T,
    depth: usize,
    conditional: bool,
    duplicates_allowed: bool,
) -> bool {
    let Some(old) = names.get_mut(name) else {
        names.insert(name.to_owned(), Defined { value, depth, conditional, ambiguous: false });
        return true;
    };
    let ambiguous = old.ambiguous || old.conditional || conditional;
    if depth <= old.depth {
        *old = Defined { value, depth, conditional, ambiguous };
    } else {
        old.ambiguous = ambiguous;
    }
    ambiguous || duplicates_allowed
}

/// One scope: the root file or a `mod`, with everything it imports.
#[derive(Debug, Clone, Default)]
pub struct Module {
    pub(super) recipes: BTreeMap<String, Defined<Recipe>>,
    pub(super) variables: BTreeMap<String, Defined<Assignment>>,
    pub(super) functions: BTreeMap<String, Defined<Function>>,
    pub(super) aliases: BTreeMap<String, Defined<Alias>>,
    pub(super) settings: Vec<Setting>,
    pub(super) unexports: BTreeSet<String>,
    /// A `just` started by one of this module's recipes finds the graph's
    /// root file, because that is the nearest one above the directory its
    /// recipes run in.
    pub(super) nested_calls_reach_root: bool,
}

impl Module {
    pub(super) fn enabled(&self, setting: &str) -> bool {
        self.settings.iter().any(|set| set.name == setting && set.enabled)
    }

    /// The recipe each name runs once overrides are resolved.
    pub fn recipes(&self) -> impl Iterator<Item = &Recipe> {
        self.recipes.values().map(|defined| &defined.value)
    }

    /// The assignment each variable has once overrides are resolved.
    pub fn variables(&self) -> impl Iterator<Item = &Assignment> {
        self.variables.values().map(|defined| &defined.value)
    }

    pub fn settings(&self) -> &[Setting] {
        &self.settings
    }

    pub fn unexports(&self) -> impl Iterator<Item = &str> {
        self.unexports.iter().map(String::as_str)
    }

    /// Each alias and the recipe path it names.
    pub fn aliases(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.aliases.values().map(|alias| (alias.value.name.as_str(), alias.value.target.as_slice()))
    }
}

/// Everything a root Just file can run.
#[derive(Debug, Clone)]
pub struct JustGraph {
    /// Every Just file read, and the SHA-256 of its bytes.
    files: BTreeMap<String, String>,
    /// Keyed by module path; the root is the empty one.
    modules: BTreeMap<Vec<String>, Module>,
    problem: Option<Problem>,
}

/// A file waiting to be parsed into its module.
struct Pending {
    path: String,
    depth: usize,
    /// The files that led here, to refuse a cycle.
    chain: Vec<String>,
    module: Vec<String>,
}

struct Parsed {
    path: String,
    depth: usize,
    items: Vec<Item>,
    imports: Vec<String>,
}

impl JustGraph {
    /// Read `root` and everything it imports or declares as a module. The
    /// inner `Err` names a blob the repository does not have.
    ///
    /// Anything else that prevents an interpretation (a syntax error, a
    /// missing import, a cycle) is kept as [`Self::problem`]; the other files
    /// are still read, since their bytes are then what a comparison uses.
    ///
    /// # Errors
    ///
    /// Only when Git itself cannot answer.
    pub async fn load(tree: &GitTreeView<'_>, root: &str) -> Result<Result<Self, ObjectId>, EvidenceError> {
        let mut graph = Self { files: BTreeMap::new(), modules: BTreeMap::new(), problem: None };
        // Keyed like `just`'s own loader, so a file imported by two modules is
        // read into both, and one imported twice keeps its first depth.
        let mut parsed: BTreeMap<(Vec<String>, String), Parsed> = BTreeMap::new();
        let mut roots: BTreeMap<Vec<String>, String> = BTreeMap::new();
        roots.insert(Vec::new(), root.to_owned());
        let mut stack =
            vec![Pending { path: root.to_owned(), depth: 0, chain: vec![root.to_owned()], module: Vec::new() }];
        while let Some(pending) = stack.pop() {
            let key = (pending.module.clone(), pending.path.clone());
            if parsed.contains_key(&key) {
                continue;
            }
            let bytes = match tree.read(&pending.path).await? {
                TreeRead::Found(bytes) => bytes,
                TreeRead::MissingObject(id) => return Ok(Err(id)),
                TreeRead::Absent => {
                    graph.refuse(&pending.path, 1, "no such file at this commit");
                    continue;
                }
            };
            graph.files.insert(pending.path.clone(), biscuit_hash::sha256_hash_bytes(&bytes));
            let items = match std::str::from_utf8(&bytes) {
                Err(_) => {
                    graph.refuse(&pending.path, 1, "not UTF-8");
                    Vec::new()
                }
                Ok(text) => parse(&pending.path, text).unwrap_or_else(|problem| {
                    graph.problem.get_or_insert(problem);
                    Vec::new()
                }),
            };
            let mut imports = Vec::new();
            for item in &items {
                let Item::Inclusion(inclusion) = item else { continue };
                if inclusion.attributes.iter().any(|attribute| PLATFORMS.contains(&attribute.name.as_str())) {
                    graph.refuse(&pending.path, inclusion.line, "an import or module depends on the operating system");
                }
                let target = match included_file(tree, parent(&pending.path), inclusion) {
                    Ok(Some(target)) => target,
                    Ok(None) if inclusion.optional => continue,
                    Ok(None) => {
                        graph.refuse(&pending.path, inclusion.line, "missing import or module file");
                        continue;
                    }
                    Err(message) => {
                        graph.refuse(&pending.path, inclusion.line, message);
                        continue;
                    }
                };
                if pending.chain.contains(&target) {
                    graph.refuse(&pending.path, inclusion.line, "circular import");
                    continue;
                }
                let mut module = pending.module.clone();
                match &inclusion.module {
                    Some(name) => {
                        module.push(name.clone());
                        if roots.insert(module.clone(), target.clone()).is_some() {
                            graph.refuse(&pending.path, inclusion.line, "module defined twice");
                        }
                    }
                    None => imports.push(target.clone()),
                }
                let mut chain = pending.chain.clone();
                chain.push(target.clone());
                stack.push(Pending { path: target, depth: pending.depth + 1, chain, module });
            }
            parsed.insert(key, Parsed { path: pending.path, depth: pending.depth, items, imports });
        }
        for (module, file) in roots {
            let mut built = graph.build(&module, &file, &parsed);
            built.nested_calls_reach_root = nearest_root(tree, parent(&file)).as_deref() == Some(root);
            graph.modules.insert(module, built);
        }
        Ok(Ok(graph))
    }

    fn refuse(&mut self, path: &str, line: usize, message: impl Into<String>) {
        self.problem.get_or_insert(Problem { path: path.to_owned(), line, message: message.into() });
    }

    /// Every file read, with the SHA-256 of its bytes.
    pub fn files(&self) -> &BTreeMap<String, String> {
        &self.files
    }

    /// The first thing that could not be interpreted.
    pub fn problem(&self) -> Option<&Problem> {
        self.problem.as_ref()
    }

    /// Every scope by module path; the root is the empty path.
    pub fn modules(&self) -> &BTreeMap<Vec<String>, Module> {
        &self.modules
    }

    /// Merge a module's files in the order `just` does: the file itself, then
    /// its imports, last one first. A definition replaces an earlier one
    /// unless it comes from a deeper file, so a shallower file overrides what
    /// it imports, and of two equally deep imports the first wins.
    fn build(
        &mut self,
        path: &[String],
        file: &str,
        parsed: &BTreeMap<(Vec<String>, String), Parsed>,
    ) -> Module {
        let mut module = Module::default();
        let mut ordered: Vec<&Parsed> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut stack = vec![file.to_owned()];
        while let Some(next) = stack.pop() {
            let Some(parsed) = parsed.get(&(path.to_vec(), next)) else { continue };
            stack.extend(parsed.imports.iter().filter(|import| seen.insert((*import).clone())).cloned());
            ordered.push(parsed);
        }
        for parsed in &ordered {
            for item in &parsed.items {
                let Item::Setting(setting) = item else { continue };
                if module.settings.iter().any(|other| other.name == setting.name) {
                    self.refuse(&parsed.path, setting.line, format!("setting `{}` is set twice", setting.name));
                }
                if platform_dependent(item) {
                    self.refuse(&parsed.path, setting.line, "a setting depends on the operating system");
                }
                module.settings.push(setting.clone());
            }
        }
        module.settings.sort_by(|a, b| a.name.cmp(&b.name));
        let duplicate_recipes = module.enabled("allow-duplicate-recipes");
        let duplicate_variables = module.enabled("allow-duplicate-variables");
        for Parsed { path, depth, items, .. } in ordered {
            for item in items {
                let conditional = platform_dependent(item);
                let defined = match item {
                    Item::Recipe(recipe) => define(
                        &mut module.recipes, &recipe.name, recipe.clone(), *depth, conditional, duplicate_recipes,
                    ),
                    Item::Assignment(variable) => define(
                        &mut module.variables, &variable.name, variable.clone(), *depth, conditional, duplicate_variables,
                    ),
                    Item::Function(function) => {
                        define(&mut module.functions, &function.name, function.clone(), *depth, conditional, false)
                    }
                    Item::Alias(alias) => {
                        define(&mut module.aliases, &alias.name, alias.clone(), *depth, conditional, false)
                    }
                    Item::Unexport(unexport) => {
                        module.unexports.insert(unexport.name.clone());
                        true
                    }
                    Item::Inclusion(_) | Item::Setting(_) => true,
                };
                if !defined {
                    self.refuse(path, item.line(), "a name is defined twice");
                }
            }
        }
        module
    }
}

fn platform_dependent(item: &Item) -> bool {
    item.attributes().iter().any(|attribute| PLATFORMS.contains(&attribute.name.as_str()))
}

/// The file an `import` or `mod` names; `None` when the tree has none.
fn included_file(tree: &GitTreeView<'_>, directory: &str, inclusion: &Inclusion) -> Result<Option<String>, String> {
    let resolve = |path: &str| {
        if path.starts_with("~/") {
            return Err("a path outside the repository".to_owned());
        }
        join(directory, path).ok_or_else(|| "a path outside the repository".to_owned())
    };
    let candidates = match (&inclusion.module, &inclusion.path) {
        (None, path) => {
            let target = resolve(path.as_deref().unwrap_or_default())?;
            if tree.crosses_symlink(&target) {
                return Err("an import through a symlink".to_owned());
            }
            return Ok(tree.is_file(&target).then_some(target));
        }
        (Some(_), Some(path)) => {
            let target = resolve(path)?;
            if tree.is_file(&target) {
                return Ok(Some(target));
            }
            vec![(target.clone(), vec!["mod.just".to_owned()], false), (target, root_names(), true)]
        }
        (Some(name), None) => {
            let nested = resolve(name)?;
            vec![
                (directory.to_owned(), vec![format!("{name}.just")], false),
                (nested.clone(), vec!["mod.just".to_owned()], false),
                (nested, root_names(), true),
            ]
        }
    };
    let mut found: Vec<String> = Vec::new();
    for (directory, names, any_case) in candidates {
        if tree.crosses_symlink(&directory) {
            return Err("a module through a symlink".to_owned());
        }
        let matches = tree.under(&directory).filter(|file| !file.contains('/')).filter(|file| {
            names.iter().any(|name| if any_case { file.eq_ignore_ascii_case(name) } else { file == name })
        });
        found.extend(matches.map(|file| if directory.is_empty() { file.to_owned() } else { format!("{directory}/{file}") }));
    }
    if found.len() > 1 {
        return Err(format!("ambiguous module file: {}", found.join(", ")));
    }
    Ok(found.pop())
}

fn root_names() -> Vec<String> {
    ROOT_NAMES.iter().map(|name| (*name).to_owned()).collect()
}

/// The Just file a bare `just` finds from `directory`: the nearest one in it
/// or above it.
fn nearest_root(tree: &GitTreeView<'_>, directory: &str) -> Option<String> {
    let mut directory = directory;
    loop {
        let found = tree
            .under(directory)
            .filter(|file| !file.contains('/'))
            .find(|file| ROOT_NAMES.iter().any(|name| file.eq_ignore_ascii_case(name)));
        if let Some(file) = found {
            return join(directory, file);
        }
        if directory.is_empty() {
            return None;
        }
        directory = parent(directory);
    }
}
