//! What a set of recipes executes, as text two commits can be compared by.

use std::collections::{BTreeMap, BTreeSet};

use super::graph::{JustGraph, Module};
use super::model::{Attribute, Fragment, ParameterKind, Recipe, References};
use super::shell::{Call, INTERPOLATION, JUST_EXECUTABLE, Word, calls};

/// Attributes that describe a recipe without changing how it runs.
const DESCRIPTIVE: &[&str] = &["doc", "group", "private"];

/// `just` options that neither choose a Just file nor print one.
const PASSIVE_OPTIONS: &[&str] = &[
    "-q", "--quiet", "-v", "--verbose", "-n", "--dry-run", "--yes", "--one", "--no-deps", "--unstable",
    "--timestamp", "--explain", "--highlight", "--no-highlight",
];

/// The interpreters whose `just` calls [`calls`] can find.
const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "ksh"];

/// Everything that decides what a set of recipes executes.
///
/// Two closures are equal only when nothing the interpretation covers
/// differs. A script a recipe starts, a file a `read()` opens, and the
/// caller's environment are not covered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closure {
    /// The reached settings, variables, and recipes, in a fixed order.
    Refined(Vec<String>),
    /// The interpretation was incomplete, so every file the root imports
    /// counts in full: its path and the SHA-256 of its bytes.
    Whole { files: BTreeMap<String, String>, reason: String },
}

/// The closure of `entries`, recipe paths (`name` or `module::name`) in the
/// root file's scope.
pub fn resolve(graph: &JustGraph, entries: &[&str]) -> Closure {
    let whole = |reason: String| Closure::Whole { files: graph.files().clone(), reason };
    if let Some(problem) = graph.problem() {
        return whole(problem.to_string());
    }
    let mut resolver = Resolver { graph, lines: BTreeMap::new(), pending: Vec::new() };
    let resolved = entries
        .iter()
        .try_for_each(|entry| {
            let path: Vec<String> = entry.split("::").map(str::to_owned).collect();
            resolver.reach(&[], &path).map(|_| ())
        })
        .and_then(|()| resolver.run());
    match resolved {
        Ok(()) => Closure::Refined(resolver.lines.into_values().flatten().collect()),
        Err(reason) => whole(reason),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Setting,
    Unexport,
    Alias,
    Function,
    Variable,
    Recipe,
}

type Key = (Part, Vec<String>, String);

struct Resolver<'g> {
    graph: &'g JustGraph,
    /// What each reached definition contributes; a key marks it reached.
    lines: BTreeMap<Key, Vec<String>>,
    pending: Vec<(Vec<String>, &'g Recipe)>,
}

impl<'g> Resolver<'g> {
    fn run(&mut self) -> Result<(), String> {
        while let Some((scope, recipe)) = self.pending.pop() {
            self.recipe(&scope, recipe)?;
        }
        Ok(())
    }

    fn module(&self, scope: &[String]) -> Option<&'g Module> {
        self.graph.modules().get(scope)
    }

    /// Record a definition once. False when it was already reached.
    fn add(&mut self, part: Part, scope: &[String], name: &str, text: Vec<String>) -> bool {
        let label = match part {
            Part::Setting => "setting",
            Part::Unexport => "unexport",
            Part::Alias => "alias",
            Part::Function => "function",
            Part::Variable => "variable",
            Part::Recipe => "recipe",
        };
        let key = (part, scope.to_vec(), name.to_owned());
        if self.lines.contains_key(&key) {
            return false;
        }
        let qualified = qualified(scope, name);
        // One prefixed line per physical line, so no text can be read as
        // another definition's.
        let lines = text
            .iter()
            .flat_map(|text| text.split('\n'))
            .map(|line| format!("{label} {qualified}: {line}"))
            .collect();
        self.lines.insert(key, lines);
        true
    }

    /// Reach the recipe or alias `path` names from `scope`.
    fn reach(&mut self, scope: &[String], path: &[String]) -> Result<&'g Recipe, String> {
        let unresolved = || format!("recipe `{}` is not defined", qualified(scope, &path.join("::")));
        let (name, modules) = path.split_last().ok_or_else(unresolved)?;
        let scope: Vec<String> = scope.iter().chain(modules).cloned().collect();
        let module = self.module(&scope).ok_or_else(unresolved)?;
        if let Some(recipe) = module.recipes.get(name) {
            if recipe.ambiguous {
                return Err(format!("recipe `{}` depends on the operating system", qualified(&scope, name)));
            }
            if !self.lines.contains_key(&(Part::Recipe, scope.clone(), name.clone())) {
                self.pending.push((scope, &recipe.value));
            }
            return Ok(&recipe.value);
        }
        let alias = module.aliases.get(name).ok_or_else(unresolved)?;
        // An alias cannot name another alias, so this recurses once.
        if alias.ambiguous || alias.value.target == [name.clone()] {
            return Err(format!("alias `{}` cannot be followed", qualified(&scope, name)));
        }
        let mut text = executed(&alias.value.attributes);
        text.push(alias.value.target.join("::"));
        self.add(Part::Alias, &scope, name, text);
        self.reach(&scope, &alias.value.target)
    }

    /// The settings and exported variables every recipe of `scope` runs with,
    /// and those of the modules around it.
    fn environment(&mut self, scope: &[String]) -> Result<(), String> {
        for depth in 0..=scope.len() {
            let scope = &scope[..depth];
            let Some(module) = self.module(scope) else { continue };
            for setting in &module.settings {
                if self.add(Part::Setting, scope, &setting.name, vec![setting.text.clone()]) {
                    self.names(scope, &setting.references, &BTreeSet::new())?;
                }
            }
            for name in &module.unexports {
                self.add(Part::Unexport, scope, name, vec![String::new()]);
            }
            let export_all = module.enabled("export");
            for (name, variable) in &module.variables {
                if export_all || variable.value.export || variable.value.eager {
                    self.variable(scope, name)?;
                }
            }
        }
        Ok(())
    }

    /// Reach every variable and function `references` names. `shadows` are
    /// parameters, which hide a variable of the same name. A name nothing
    /// defines is a built-in constant or function, or an attribute's
    /// argument keyword.
    fn names(
        &mut self,
        scope: &[String],
        references: &References,
        shadows: &BTreeSet<String>,
    ) -> Result<(), String> {
        for name in references.variables.difference(shadows) {
            self.variable(scope, name)?;
        }
        let Some(module) = self.module(scope) else { return Ok(()) };
        for name in &references.functions {
            let Some(function) = module.functions.get(name) else { continue };
            if function.ambiguous {
                return Err(format!("function `{}` depends on the operating system", qualified(scope, name)));
            }
            let mut text = executed(&function.value.attributes);
            text.push(function.value.text.clone());
            if self.add(Part::Function, scope, name, text) {
                self.names(scope, &function.value.references, &BTreeSet::new())?;
            }
        }
        Ok(())
    }

    fn variable(&mut self, scope: &[String], name: &str) -> Result<(), String> {
        let Some(variable) = self.module(scope).and_then(|module| module.variables.get(name)) else {
            return Ok(());
        };
        if variable.ambiguous {
            return Err(format!("variable `{}` depends on the operating system", qualified(scope, name)));
        }
        let mut text = executed(&variable.value.attributes);
        text.push(variable.value.text.clone());
        if self.add(Part::Variable, scope, name, text) {
            self.names(scope, &variable.value.references, &BTreeSet::new())?;
        }
        Ok(())
    }

    fn recipe(&mut self, scope: &[String], recipe: &'g Recipe) -> Result<(), String> {
        let module = self.module(scope).ok_or("a recipe outside every module")?;
        let attribute = |name: &str| recipe.attributes.iter().find(|attribute| attribute.name == name);
        let script_attribute = attribute("script").is_some();
        let script = recipe.is_shebang()
            || script_attribute
            || (module.enabled("default-script") && attribute("shell").is_none());

        // `just` drops these lines before the shell sees them; a script's
        // interpreter receives every line.
        let mut body = Vec::new();
        let mut continued = false;
        for line in &recipe.body {
            let comment = !script && !continued && module.enabled("ignore-comments") && line.starts_with("#");
            if !comment {
                body.push(line);
            }
            continued = !comment && line.continues();
        }

        let mut text = executed(&recipe.attributes);
        text.push(recipe.header.clone());
        text.extend(body.iter().map(|line| format!("    {}", line.text())));
        if !self.add(Part::Recipe, scope, &recipe.name, text) {
            return Ok(());
        }
        self.environment(scope)?;

        // A default sees only the parameters before it.
        let mut parameters = BTreeSet::new();
        for parameter in &recipe.parameters {
            if let Some(default) = &parameter.default {
                self.names(scope, default, &parameters)?;
            }
            parameters.insert(parameter.name.clone());
        }
        for attribute in recipe.attributes.iter().filter(|attribute| !descriptive(attribute)) {
            self.names(scope, &attribute.references, &parameters)?;
        }
        for dependency in &recipe.dependencies {
            self.names(scope, &dependency.arguments, &parameters)?;
            self.reach(scope, &dependency.path)?;
        }
        let mut logical: Vec<String> = Vec::new();
        let mut continued = false;
        for line in &body {
            let mut shell = String::new();
            for fragment in &line.fragments {
                match fragment {
                    Fragment::Text(text) => shell.push_str(&text.replace("{{{{", "{{")),
                    Fragment::Interpolation { references, .. } => {
                        self.names(scope, references, &parameters)?;
                        shell.push(if references.functions.contains("just_executable") {
                            JUST_EXECUTABLE
                        } else {
                            INTERPOLATION
                        });
                    }
                }
            }
            let next = shell.strip_suffix('\\').map(str::to_owned);
            let shell = next.clone().unwrap_or(shell);
            match logical.last_mut().filter(|_| continued) {
                Some(open) => open.push_str(&shell),
                None => logical.push(shell),
            }
            continued = next.is_some();
        }
        let found = nested_calls(recipe, script, &logical)?;
        if found.is_empty() {
            return Ok(());
        }
        // A nested `just` searches for its Just file from the directory the
        // recipe runs in.
        let elsewhere = !module.nested_calls_reach_root
            || attribute("no-cd").is_some()
            || attribute("working-directory").is_some()
            || module.enabled("no-cd")
            || module.settings.iter().any(|setting| setting.name == "working-directory");
        for call in found {
            let words = match &call {
                Call::Dynamic(reason) => {
                    return Err(format!("recipe `{}` has a dynamic call: {reason}", qualified(scope, &recipe.name)));
                }
                Call::Argument(words) if !self.names_a_recipe(words) => continue,
                Call::Command(words) | Call::Argument(words) => words,
            };
            if elsewhere {
                return Err(format!(
                    "recipe `{}` calls `just` from a directory where it may find another Just file",
                    qualified(scope, &recipe.name)
                ));
            }
            self.command(words)
                .map_err(|reason| format!("recipe `{}` calls `just`: {reason}", qualified(scope, &recipe.name)))?;
        }
        Ok(())
    }

    fn names_a_recipe(&self, words: &[Word]) -> bool {
        let Some(first) = words.first().filter(|word| !word.dynamic) else { return false };
        let Some(root) = self.module(&[]) else { return false };
        root.recipes.contains_key(&first.text)
            || root.aliases.contains_key(&first.text)
            || first.text.contains("::")
            || self.module(std::slice::from_ref(&first.text)).is_some()
    }

    /// Reach every recipe one `just` command line runs.
    fn command(&mut self, words: &[Word]) -> Result<(), String> {
        let mut words = words.iter().peekable();
        while let Some(word) = words.peek() {
            if word.dynamic {
                return Err("the recipe name is computed".to_owned());
            }
            if matches!(word.text.as_str(), "-V" | "--version" | "-h" | "--help") {
                return Ok(());
            }
            let overrides = word.text.split_once('=').is_some_and(|(name, _)| !name.starts_with('-'));
            if !overrides && !PASSIVE_OPTIONS.contains(&word.text.as_str()) {
                break;
            }
            words.next();
        }
        if words.peek().is_none() {
            return Err("it runs the default recipe".to_owned());
        }
        while let Some(word) = words.next() {
            if word.dynamic {
                return Err("the recipe name is computed".to_owned());
            }
            if word.text.starts_with('-') {
                return Err(format!("option `{}` may choose another Just file", word.text));
            }
            let mut path: Vec<String> = word.text.split("::").map(str::to_owned).collect();
            // `just module recipe` is `just module::recipe`.
            while self.module(&path).is_some() {
                let next = words.next().filter(|word| !word.dynamic).ok_or("a module's default or computed recipe")?;
                path.push(next.text.clone());
            }
            let recipe = self.reach(&[], &path)?;
            let variadic = recipe.parameters.iter().any(|parameter| parameter.kind != ParameterKind::Singular);
            let options = recipe.attributes.iter().any(|attribute| attribute.name == "arg");
            if variadic {
                return Ok(());
            }
            // An option takes a name and a value. Words past what the recipe
            // accepts name further recipes.
            let accepted = recipe.parameters.len() * if options { 2 } else { 1 };
            for _ in 0..accepted {
                match words.next() {
                    Some(word) if word.splits => {
                        return Err(format!("an argument of `{}` may expand to further recipes", path.join("::")));
                    }
                    Some(_) => {}
                    None => break,
                }
            }
        }
        Ok(())
    }
}

/// The `just` calls in a recipe's logical lines.
fn nested_calls(recipe: &Recipe, script: bool, lines: &[String]) -> Result<Vec<Call>, String> {
    if script && !runs_a_shell(recipe) {
        let mentions = lines.iter().skip(1).any(|line| {
            line.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))).any(|word| word == "just")
                || line.contains(JUST_EXECUTABLE)
        });
        return if mentions {
            Err(format!("recipe `{}` may start `just` from a script that is not shell", recipe.name))
        } else {
            Ok(Vec::new())
        };
    }
    let mut found = Vec::new();
    let mut changed_directory = false;
    for line in lines {
        if !script {
            // Each line has its own shell.
            changed_directory = false;
        }
        let line = if script { line } else { line.trim_start_matches(['@', '-', '?']) };
        found.extend(calls(line, &mut changed_directory));
    }
    Ok(found)
}

/// Whether a script's interpreter is a shell. A `[script]` without a command
/// uses `sh` unless `set script-interpreter` says otherwise, which the
/// interpretation does not follow.
fn runs_a_shell(recipe: &Recipe) -> bool {
    let command = if recipe.is_shebang() {
        recipe.body.first().map(|line| line.text()).unwrap_or_default()
    } else {
        recipe
            .attributes
            .iter()
            .find(|attribute| attribute.name == "script")
            .map(|attribute| attribute.text.clone())
            .unwrap_or_default()
    };
    command
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| SHELLS.contains(&word))
}

fn descriptive(attribute: &Attribute) -> bool {
    DESCRIPTIVE.contains(&attribute.name.as_str())
}

/// The attributes that can change what runs, including unknown ones.
fn executed(attributes: &[Attribute]) -> Vec<String> {
    attributes
        .iter()
        .filter(|attribute| !descriptive(attribute))
        .map(|attribute| format!("[{}]", attribute.text))
        .collect()
}

fn qualified(scope: &[String], name: &str) -> String {
    scope.iter().map(String::as_str).chain([name]).collect::<Vec<_>>().join("::")
}
