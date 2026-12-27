//! Every runnable test of a source in each of its placements, with what its
//! attributes, and those of the modules on its route from the crate root,
//! say about running it: conditions, `#[ignore]`, and attribute macros that
//! may turn it into other tests.

use std::collections::HashMap;

use tree_sitter::Node;

use super::RustResolver;
use super::facts::{FileFacts, name_key, text};
use super::placement::unplaced;
use crate::blast_radius::{NameMatch, UnplacedReason};
use crate::file::extract::attributes::{
    first_named_non_comment, rust_attribute_node, rust_attribute_path_tokens, rust_cfg_attr_payload,
    rust_outer_attribute_nodes,
};
use crate::package::references::resolver::{ListedTest, TestPlacementFact, UseSite};

/// Attributes the language and its tools define on a function; any other
/// path is an attribute macro.
pub(super) const BUILT_IN: &[&str] = &[
    "allow", "automatically_derived", "cold", "coverage", "deny", "deprecated", "doc", "expect", "export_name", "forbid",
    "inline", "instruction_set", "link_section", "must_use", "naked", "no_mangle", "optimize", "should_panic",
    "target_feature", "track_caller", "unsafe", "warn",
];

/// Namespaces of tool attributes, which no macro can define.
pub(super) const TOOLS: &[&str] = &["clippy", "diagnostic", "miri", "rust_analyzer", "rustfmt"];

/// What the attributes of one item say.
#[derive(Debug, Clone, Default)]
struct Written {
    /// `cfg` predicates other than exactly `test`, as written; one inside
    /// a `cfg_attr` is the whole `cfg_attr(…)`, which decides it.
    conditions: Vec<String>,
    ignored: bool,
    rstest: bool,
    macros: bool,
}

/// The `cfg` predicates other than exactly `test` in the attribute of a
/// module, as written.
pub(super) fn conditions(attribute: Node<'_>, source: &str) -> Vec<String> {
    let mut written = Written::default();
    written.read_attribute(attribute, source);
    written.conditions
}

impl Written {
    fn read_attribute(&mut self, attribute: Node<'_>, source: &str) {
        let Some(path) = first_named_non_comment(attribute) else { return };
        let whole = text(attribute, source);
        self.read(&[path], attribute.child_by_field_name("arguments"), source, whole, None);
    }

    /// Reads one attribute; `gate` is the `cfg_attr` that decides whether it
    /// applies, when one does and its predicate is not exactly `test`.
    fn read(&mut self, path: &[Node<'_>], arguments: Option<Node<'_>>, source: &str, whole: &str, gate: Option<&str>) {
        let tokens = rust_attribute_path_tokens(path, source);
        match tokens.iter().map(AsRef::as_ref).collect::<Vec<&str>>().as_slice() {
            ["cfg"] => match (gate, arguments) {
                (Some(gate), _) => self.condition(gate),
                (None, Some(arguments)) if !is_exactly_test(arguments, source) => {
                    let predicate = text(arguments, source);
                    self.condition(predicate.get(1..predicate.len().saturating_sub(1)).unwrap_or(predicate).trim());
                }
                (None, _) => {}
            },
            ["cfg_attr"] => {
                let Some(arguments) = arguments else { return };
                let gate = gate.or((!is_exactly_test(arguments, source)).then_some(whole));
                for payload in rust_cfg_attr_payload(arguments) {
                    let split = payload.iter().position(|token| matches!(token.kind(), "token_tree" | "=")).unwrap_or(payload.len());
                    let nested = payload.get(split).filter(|token| token.kind() == "token_tree").copied();
                    self.read(&payload[..split], nested, source, whole, gate);
                }
            }
            ["test"] | ["tokio", "::", "test"] => self.gated(gate),
            ["rstest"] | ["rstest", "::", "rstest"] => {
                self.rstest = true;
                self.gated(gate);
            }
            ["ignore"] => self.ignored = true,
            [name] if BUILT_IN.contains(name) => {}
            [tool, "::", ..] if TOOLS.contains(tool) => {}
            _ => self.macros = true,
        }
    }

    /// A marker behind `gate` makes the function a test only where the gate
    /// holds.
    fn gated(&mut self, gate: Option<&str>) {
        if let Some(gate) = gate {
            self.condition(gate);
        }
    }

    fn condition(&mut self, condition: &str) {
        self.conditions.push(condition.to_owned());
    }
}

/// Whether the predicate of a `cfg(…)` or `cfg_attr(…, …)` argument tree is
/// the single identifier `test`.
fn is_exactly_test(arguments: Node<'_>, source: &str) -> bool {
    let mut cursor = arguments.walk();
    let predicate: Vec<Node<'_>> = arguments
        .children(&mut cursor)
        .skip(1)
        .take_while(|token| !matches!(token.kind(), "," | ")" | "]" | "}"))
        .filter(|token| !matches!(token.kind(), "line_comment" | "block_comment"))
        .collect();
    matches!(predicate.as_slice(), [name] if name.kind() == "identifier" && name_key(text(*name, source)) == "test")
}

/// The attributes of each module-level function, by the start of its name,
/// read in one pass over the source.
fn functions(root: Node<'_>, source: &str) -> HashMap<u32, Written> {
    let mut found = HashMap::new();
    let mut lists = vec![root];
    while let Some(list) = lists.pop() {
        let mut attributes: Vec<Node<'_>> = Vec::new();
        let mut cursor = list.walk();
        for node in list.children(&mut cursor) {
            match node.kind() {
                "attribute_item" => {
                    attributes.extend(rust_attribute_node(node));
                    continue;
                }
                "line_comment" | "block_comment" => continue,
                "mod_item" => lists.extend(node.child_by_field_name("body")),
                "function_item" => {
                    if let Some(name) = node.child_by_field_name("name") {
                        let mut written = Written::default();
                        for &attribute in &attributes {
                            written.read_attribute(attribute, source);
                        }
                        found.insert(name.start_byte() as u32, written);
                    }
                }
                _ => {}
            }
            attributes.clear();
        }
    }
    found
}

fn joined<'c>(conditions: impl Iterator<Item = &'c String>) -> Option<String> {
    let mut distinct: Vec<&str> = Vec::new();
    for condition in conditions {
        if !distinct.contains(&condition.as_str()) {
            distinct.push(condition);
        }
    }
    match distinct.as_slice() {
        [] => None,
        [one] => Some((*one).to_owned()),
        several => Some(format!("all({})", several.join(", "))),
    }
}

/// The conditions a file writes around its own module `local`: all a test
/// with no known route can be given.
fn file_conditions(facts: &FileFacts, mut local: usize) -> Vec<String> {
    let mut steps = Vec::new();
    loop {
        let mut step = Vec::new();
        let holder = facts
            .modules
            .iter()
            .enumerate()
            .find_map(|(at, module)| module.mods.iter().find(|decl| decl.inline == Some(local)).map(|decl| (at, decl)));
        if let Some((_, decl)) = holder {
            step.extend(decl.conditions.iter().cloned());
        }
        step.extend(facts.modules[local].inner_conditions.iter().cloned());
        steps.push(step);
        match holder {
            Some((parent, _)) => local = parent,
            None => break,
        }
    }
    steps.into_iter().rev().flatten().collect()
}

impl RustResolver {
    /// See [`PackageResolver::may_be_rewritten`](crate::package::references::resolver::PackageResolver::may_be_rewritten).
    pub(super) fn rust_may_be_rewritten(&self, site: &UseSite<'_>, byte: u32) -> bool {
        let Some(syntax) = self.site_syntax(site) else { return false };
        let name = syntax.tree.root_node().descendant_for_byte_range(byte as usize, byte as usize);
        let Some(function) = name.and_then(|name| name.parent()).filter(|node| node.kind() == "function_item") else { return false };
        let mut written = Written::default();
        for attribute in rust_outer_attribute_nodes(function) {
            written.read_attribute(attribute, site.source.source());
        }
        written.macros
    }

    /// See [`PackageResolver::list_tests`](crate::package::references::resolver::PackageResolver::list_tests).
    /// The placements are those [`Self::rust_test_placements`] gives each
    /// test, without searching the tree again for every one.
    ///
    /// One item macro anywhere in a package could generate a `mod` of any
    /// file, so that possibility alone unplaces only a test nothing else
    /// places. An unfinished module graph unplaces every test.
    pub(super) fn rust_list_tests(&self, site: &UseSite<'_>) -> Vec<ListedTest> {
        let tests: Vec<_> = site.index.symbols.iter().filter(|record| record.visibility.is_runnable_test).collect();
        if tests.is_empty() {
            return Vec::new();
        }
        let Some(syntax) = self.site_syntax(site) else { return Vec::new() };
        let source = site.source.source();
        let functions = functions(syntax.tree.root_node(), source);
        let file = self.by_path.get(site.path).copied().filter(|_| self.cargo_package);
        let mut routes: HashMap<usize, Vec<String>> = HashMap::new();
        let mut locals: HashMap<usize, Vec<String>> = HashMap::new();
        let mut listed = Vec::new();
        for record in tests {
            let Some(name) = record.source.name_span.as_ref() else { continue };
            let Some(written) = functions.get(&name.start_byte) else { continue };
            let local = syntax.facts.module_at(name.start_byte);
            let facts: Vec<TestPlacementFact> = match file {
                Some(file) => {
                    let spelled = source.get(name.start_byte as usize..name.end_byte as usize).unwrap_or_default();
                    let name_match = if written.rstest { NameMatch::Prefix } else { NameMatch::Exact };
                    self.placements_at(file, local, &name_key(spelled), name_match)
                }
                None if self.cargo_package => vec![unplaced(None, UnplacedReason::NoCrateRoot)],
                None => vec![unplaced(None, UnplacedReason::NoCargoPackage)],
            };
            let placed = !self.graph.incomplete && facts.iter().any(|fact| fact.key.is_some());
            for fact in facts.into_iter().filter(|fact| !(placed && fact.placement.may_be_macro_generated())) {
                let around = match fact.key {
                    Some(key) => routes.entry(key.module).or_insert_with(|| self.route_conditions(key.module)),
                    None => locals.entry(local).or_insert_with(|| file_conditions(&syntax.facts, local)),
                };
                listed.push(ListedTest {
                    path: site.path.to_path_buf(),
                    id: record.id.clone(),
                    placement: fact.placement,
                    condition: joined(around.iter().chain(&written.conditions)),
                    ignored: written.ignored,
                    expands: written.rstest || written.macros,
                });
            }
        }
        listed
    }

    /// The conditions on the authored route from the crate root to
    /// `module`, outermost first.
    fn route_conditions(&self, mut module: usize) -> Vec<String> {
        let mut steps = Vec::new();
        loop {
            let node = &self.graph.mods[module];
            let mut step = Vec::new();
            if let (Some(parent), Some((_, start))) = (node.parent, node.decl) {
                let holder = &self.graph.mods[parent];
                let decl = self.facts[holder.file].modules[holder.local].mods.iter().find(|decl| decl.name_start == start);
                step.extend(decl.into_iter().flat_map(|decl| decl.conditions.iter().cloned()));
            }
            step.extend(self.facts[node.file].modules[node.local].inner_conditions.iter().cloned());
            steps.push(step);
            match node.parent {
                Some(parent) => module = parent,
                None => break,
            }
        }
        steps.into_iter().rev().flatten().collect()
    }
}
