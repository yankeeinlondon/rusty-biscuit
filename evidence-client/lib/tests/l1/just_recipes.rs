//! L1: Just files parsed here against what `just` itself reports.
//!
//! `tests/fixtures/just/dumps/` holds what `just --dump` reported for every
//! fixture (`just fixtures-check` compares it with an installed `just`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use evidence_client::git_inputs::just::{Fragment, JustGraph, Module, ParameterKind, Recipe, References};
use serde_json::Value;

use crate::common::files::Files;
use crate::common::{json, ready};

pub fn load(files: &Files, root: &str) -> JustGraph {
    let repository = files.repository();
    let view = repository.view();
    ready(JustGraph::load(&view, root)).expect("in-memory reads").expect("every blob is present")
}

// ---------------------------------------------------------------------------
// Conformance with `just --dump`
// ---------------------------------------------------------------------------

fn fixtures() -> PathBuf {
    biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/just")
}

/// A fixture's files and the path of its root file.
pub fn fixture(name: &str) -> (Files, String) {
    let directory = match name {
        "repository" => fixtures().join(name),
        _ => fixtures().join("syntax").join(name),
    };
    if directory.is_dir() {
        (Files::read(&directory), "justfile".to_owned())
    } else {
        let file = format!("{name}.just");
        let text = std::fs::read_to_string(fixtures().join("syntax").join(&file)).expect("a syntax fixture");
        (Files::new(&[(&file, &text)]), file)
    }
}

type Names = (BTreeSet<String>, BTreeSet<String>);

fn names(references: &References) -> Names {
    (references.variables.clone(), references.functions.clone())
}

/// The variables and functions an expression of the dump reads.
fn dumped_names<'v>(expressions: impl IntoIterator<Item = &'v Value>) -> Names {
    let mut found = Names::default();
    let mut pending: Vec<&Value> = expressions.into_iter().collect();
    while let Some(expression) = pending.pop() {
        let Some(parts) = expression.as_array() else { continue };
        let skip = match parts.first().and_then(Value::as_str) {
            Some("variable") => {
                found.0.insert(parts[1].as_str().expect("a variable name").to_owned());
                continue;
            }
            Some("call") => {
                found.1.insert(parts[1].as_str().expect("a function name").to_owned());
                2
            }
            Some(_) => 1,
            None => 0,
        };
        pending.extend(&parts[skip..]);
    }
    found
}

/// One line per fact, so a difference shows what is wrong.
fn recipe_facts(recipe: &Recipe) -> Vec<String> {
    let name = &recipe.name;
    let mut facts = Vec::new();
    for parameter in &recipe.parameters {
        let kind = match parameter.kind {
            ParameterKind::Singular => "singular",
            ParameterKind::Plus => "plus",
            ParameterKind::Star => "star",
        };
        let default = parameter.default.as_ref().map(names);
        facts.push(format!("{name} parameter {} {kind} {} {default:?}", parameter.name, parameter.export));
    }
    for dependency in &recipe.dependencies {
        facts.push(format!("{name} dependency {} {:?}", dependency.path.join("::"), names(&dependency.arguments)));
    }
    facts.push(format!("{name} priors {}", recipe.dependencies.iter().filter(|other| !other.subsequent).count()));
    let mut attributes: Vec<&str> = recipe.attributes.iter().map(|attribute| attribute.name.as_str()).collect();
    attributes.sort_unstable();
    facts.push(format!("{name} attributes {attributes:?}"));
    facts.push(format!("{name} script {}", recipe.is_shebang() || attributes.contains(&"script")));
    for (index, line) in recipe.body.iter().enumerate() {
        for fragment in &line.fragments {
            facts.push(match fragment {
                Fragment::Text(text) => format!("{name} {index} text {text}"),
                Fragment::Interpolation { references, .. } => format!("{name} {index} reads {:?}", names(references)),
            });
        }
    }
    facts.push(format!("{name} lines {}", recipe.body.len()));
    facts
}

fn dumped_recipe_facts(name: &str, recipe: &Value) -> Vec<String> {
    let list = |value: &Value| value.as_array().expect("a list").clone();
    let text = |value: &Value| value.as_str().expect("a string").to_owned();
    let mut facts = Vec::new();
    for parameter in list(&recipe["parameters"]) {
        let default = (!parameter["default"].is_null()).then(|| dumped_names([&parameter["default"]]));
        facts.push(format!(
            "{name} parameter {} {} {} {default:?}",
            text(&parameter["name"]),
            text(&parameter["kind"]),
            parameter["export"]
        ));
    }
    for dependency in list(&recipe["dependencies"]) {
        let arguments = list(&dependency["arguments"]);
        facts.push(format!("{name} dependency {} {:?}", text(&dependency["recipe"]), dumped_names(&arguments)));
    }
    facts.push(format!("{name} priors {}", recipe["priors"]));
    let mut attributes: Vec<String> = list(&recipe["attributes"])
        .iter()
        .map(|attribute| match attribute.as_object() {
            Some(object) => object.keys().next().expect("an attribute name").clone(),
            None => text(attribute),
        })
        .collect();
    attributes.sort_unstable();
    facts.push(format!("{name} attributes {attributes:?}"));
    facts.push(format!("{name} script {}", recipe["shebang"]));
    let body = list(&recipe["body"]);
    for (index, line) in body.iter().enumerate() {
        for fragment in list(line) {
            facts.push(match fragment.as_str() {
                Some(text) => format!("{name} {index} text {text}"),
                None => format!("{name} {index} reads {:?}", dumped_names([&fragment])),
            });
        }
    }
    facts.push(format!("{name} lines {}", body.len()));
    facts
}

fn module_facts(module: &Module) -> Vec<String> {
    let mut facts: Vec<String> = module.recipes().flat_map(recipe_facts).collect();
    for variable in module.variables() {
        facts.push(format!(
            "variable {} {} {} {:?}",
            variable.name,
            variable.export,
            variable.eager,
            names(&variable.references)
        ));
    }
    facts.extend(module.aliases().map(|(name, target)| format!("alias {name} {}", target.join("::"))));
    facts.extend(module.unexports().map(|name| format!("unexport {name}")));
    // A setting written as `:= false` is dumped like an absent one.
    let switched_off = |text: &str| text.ends_with(":= false");
    facts.extend(
        module
            .settings()
            .iter()
            .filter(|setting| !switched_off(&setting.text))
            .map(|setting| format!("setting {}", setting.name)),
    );
    facts.sort();
    facts
}

fn dumped_module_facts(module: &Value) -> Vec<String> {
    let table = |key: &str| module[key].as_object().expect("a table").clone();
    let mut facts: Vec<String> =
        table("recipes").iter().flat_map(|(name, recipe)| dumped_recipe_facts(name, recipe)).collect();
    for (name, variable) in table("assignments") {
        let read = dumped_names([&variable["value"]]);
        facts.push(format!("variable {name} {} {} {read:?}", variable["export"], variable["eager"]));
    }
    for (name, alias) in table("aliases") {
        facts.push(format!("alias {name} {}", alias["target"].as_str().expect("a target")));
    }
    for name in module["unexports"].as_array().expect("unexports") {
        facts.push(format!("unexport {}", name.as_str().expect("a name")));
    }
    for (name, value) in table("settings") {
        let unset = match &value {
            Value::Bool(value) => !value,
            Value::Array(values) => values.is_empty(),
            value => value.is_null(),
        };
        if !unset {
            facts.push(format!("setting {}", name.replace('_', "-")));
        }
    }
    facts.sort();
    facts
}

fn dumped_modules(path: &[String], module: &Value, found: &mut BTreeMap<Vec<String>, Vec<String>>) {
    found.insert(path.to_vec(), dumped_module_facts(module));
    for (name, child) in module["modules"].as_object().expect("modules") {
        dumped_modules(&[path, std::slice::from_ref(name)].concat(), child, found);
    }
}

fn assert_conforms(name: &str, files: &Files, root: &str) {
    let graph = load(files, root);
    assert_eq!(graph.problem(), None, "{name}");
    let parsed: BTreeMap<Vec<String>, Vec<String>> =
        graph.modules().iter().map(|(path, module)| (path.clone(), module_facts(module))).collect();
    let mut dumped = BTreeMap::new();
    dumped_modules(&[], &json(&fixtures().join("dumps").join(format!("{name}.json"))), &mut dumped);
    assert_eq!(parsed.keys().collect::<Vec<_>>(), dumped.keys().collect::<Vec<_>>(), "{name}: modules");
    for (module, facts) in &parsed {
        let differences: Vec<String> = facts
            .iter()
            .filter(|fact| !dumped[module].contains(fact))
            .map(|fact| format!("parsed only: {fact}"))
            .chain(dumped[module].iter().filter(|fact| !facts.contains(fact)).map(|fact| format!("dumped only: {fact}")))
            .collect();
        assert!(differences.is_empty(), "{name} {module:?}:\n{}", differences.join("\n"));
        assert_eq!(facts.len(), dumped[module].len(), "{name} {module:?}: repeated facts");
    }
}

macro_rules! conformance {
    ($($name:ident),+ $(,)?) => {
        /// Every fixture with a test below.
        const FIXTURES: &[&str] = &[$(stringify!($name)),+];

        mod conforms {
            use super::{assert_conforms, fixture};
            $(
                #[test]
                fn $name() {
                    let (files, root) = fixture(stringify!($name));
                    assert_conforms(stringify!($name), &files, &root);
                    // A checkout with CRLF line ends says the same.
                    let windows = files.map_text(|text| text.replace('\n', "\r\n"));
                    assert_conforms(stringify!($name), &windows, &root);
                }
            )+
        }
    };
}

conformance!(
    aliases,
    attributes,
    bodies,
    dependencies,
    expressions,
    imports,
    modules,
    parameters,
    repository,
    settings,
    strings,
);

#[test]
fn every_fixture_has_a_dump_and_a_test() {
    let stems = |directory: PathBuf| -> BTreeSet<String> {
        std::fs::read_dir(directory)
            .expect("a fixture directory")
            .map(|entry| entry.expect("an entry").path().file_stem().expect("a stem").to_str().expect("UTF-8").to_owned())
            .collect()
    };
    let tested: BTreeSet<String> = FIXTURES.iter().map(|name| (*name).to_owned()).collect();
    assert_eq!(stems(fixtures().join("dumps")), tested);
    let mut sources = stems(fixtures().join("syntax"));
    sources.insert("repository".to_owned());
    assert_eq!(sources, tested);
}
