//! Where a Rust test runs: the module placements of a declaration in each
//! Cargo test target, its libtest runtime name there, and the nextest
//! filterset that selects it.
//!
//! Names come from the declared module names along each authored route from
//! a crate root (never from file names), so one shared source can have
//! several placements, even within one target. A route the graph could not
//! follow (a conditional path, competing or recursive declarations, a module
//! a macro may generate, an exhausted budget) is an unresolved placement
//! beside the known ones, never a guessed name. User contract:
//! `tree-hugger/docs/blast-radius.md`.

use std::fmt::Write as _;

use super::crates::{Child, TargetDescriptor};
use super::{Res, RustResolver};
use crate::blast_radius::{NameMatch, NextestPlacement, NextestTarget, RunnerPlacement, TestPlacement, UnplacedReason};
use crate::file::extract::flags::{RustTestMarker, rust_test_marker};
use crate::package::manifest::{CargoTargetKind, RustEdition};
use crate::package::references::resolver::{
    Lookup, LookupResult, PlacedEdge, PlacementIdentity, PlacementKey, TestPlacementFact, UnresolvedContext, UseSite,
};
use crate::shared::SymbolRecord;

impl RustResolver {
    /// Every placement of the runnable test `record` declared in `site`.
    pub(super) fn rust_test_placements(&self, site: &UseSite<'_>, record: &SymbolRecord) -> Vec<TestPlacementFact> {
        let unplaced = |reason| vec![unplaced(None, reason)];
        if !self.cargo_package {
            return unplaced(UnplacedReason::NoCargoPackage);
        }
        let Some(&file) = self.by_path.get(site.path) else { return unplaced(UnplacedReason::NoCrateRoot) };
        let Some(syntax) = self.site_syntax(site) else { return unplaced(UnplacedReason::IncompleteModuleGraph) };
        let source = site.source.source();
        let Some(name_span) = record.source.name_span.as_ref() else { return unplaced(UnplacedReason::NoCrateRoot) };
        let function = syntax
            .tree
            .root_node()
            .descendant_for_byte_range(name_span.start_byte as usize, name_span.end_byte as usize)
            .and_then(|name| name.parent())
            .filter(|node| node.kind() == "function_item");
        let Some(function) = function else { return unplaced(UnplacedReason::NoCrateRoot) };
        // No parent index here: the marker climbs only a few ancestors, and
        // building a whole-file index for each placed test dominated large
        // blast-radius runs.
        let name_match = match rust_test_marker(function, source) {
            Some(RustTestMarker::Rstest) => NameMatch::Prefix,
            Some(RustTestMarker::Exact) | None => NameMatch::Exact,
        };
        let written = function.child_by_field_name("name").map_or("", |name| super::facts::text(name, source));
        let function_name = super::facts::name_key(written);
        let local = syntax.facts.module_at(name_span.start_byte);
        self.placements_at(file, local, &function_name, name_match)
    }

    /// The placements of a function named `function_name` (its name key)
    /// declared in module `local` of input `file`.
    pub(super) fn placements_at(&self, file: usize, local: usize, function_name: &str, name_match: NameMatch) -> Vec<TestPlacementFact> {
        let mut out = Vec::new();
        for &module in self.graph.at.get(&(file, local)).map(Vec::as_slice).unwrap_or_default() {
            let krate = &self.graph.crates[self.graph.mods[module].krate];
            if krate.targets.is_empty() {
                out.push(unplaced(None, UnplacedReason::BuildScript));
                continue;
            }
            let mut test_name = String::new();
            for segment in self.module_names(module).into_iter().chain([function_name]) {
                if !test_name.is_empty() {
                    test_name.push_str("::");
                }
                test_name.push_str(&runtime_identifier(segment, krate.edition));
            }
            for &target in &krate.targets {
                let key = PlacementKey { target, module };
                out.push(TestPlacementFact { key: Some(key), placement: self.placement(target, &test_name, name_match) });
            }
        }
        for context in self.unresolved_contexts(file) {
            let target = context.target.map(|target| self.nextest_target(target));
            let nextest = target.map(|target| NextestPlacement {
                package: self.graph.package_name.clone(),
                target: Some(target),
                test_name: None,
                name_match: None,
                filter: None,
            });
            out.push(TestPlacementFact { key: None, placement: TestPlacement::Unplaced { reason: context.reason, nextest } });
        }
        if out.is_empty() {
            let reason = if self.graph.ambiguous_roots.contains(&file) {
                UnplacedReason::AmbiguousModuleRoute
            } else {
                UnplacedReason::NoCrateRoot
            };
            out.push(unplaced(None, reason));
        }
        out
    }

    /// The routes into `file` no known placement covers: per target where
    /// the graph knows the crate, and package-wide where a module may be
    /// generated or the graph is incomplete. Deduplicated, in a stable order.
    pub(super) fn unresolved_contexts(&self, file: usize) -> Vec<UnresolvedContext> {
        let mut out = Vec::new();
        for mount in self.graph.limited_mounts.iter().filter(|mount| mount.file == file) {
            let krate = &self.graph.crates[mount.krate];
            if krate.targets.is_empty() {
                out.push(UnresolvedContext { target: None, reason: UnplacedReason::BuildScript });
            }
            out.extend(krate.targets.iter().map(|&target| UnresolvedContext { target: Some(target), reason: mount.reason }));
        }
        if self.graph.incomplete || self.graph.may_reach_unmounted {
            out.push(UnresolvedContext { target: None, reason: UnplacedReason::IncompleteModuleGraph });
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The declared module names from the crate root down to `module`.
    fn module_names(&self, mut module: usize) -> Vec<&str> {
        let mut names = Vec::new();
        while let Some(parent) = self.graph.mods[module].parent {
            let name = self.graph.mods[parent].children.iter().find_map(|(name, children)| {
                children.iter().any(|(child, _, _)| *child == Child::Mod(module)).then_some(name.as_str())
            });
            names.push(name.expect("a mounted module is its parent's child"));
            module = parent;
        }
        names.reverse();
        names
    }

    fn nextest_target(&self, target: usize) -> NextestTarget {
        let TargetDescriptor { kind, name, test, harness, required_features, proc_macro } = &self.graph.targets[target];
        let krate = self.graph.crates.iter().find(|krate| krate.targets.contains(&target)).expect("a target's crate");
        NextestTarget {
            kind: *kind,
            name: name.clone(),
            root: self.paths[self.graph.mods[krate.root].file].clone(),
            test: *test,
            harness: *harness,
            required_features: required_features.clone(),
            proc_macro: *proc_macro,
        }
    }

    /// A known placement's runner facts: placed when every fact a selector
    /// needs is known and libtest names the target's tests.
    fn placement(&self, target: usize, test_name: &str, name_match: NameMatch) -> TestPlacement {
        let nextest_target = self.nextest_target(target);
        let package = self.graph.package_name.clone();
        if !nextest_target.harness {
            let nextest = NextestPlacement { package, target: Some(nextest_target), test_name: None, name_match: None, filter: None };
            return TestPlacement::Unplaced { reason: UnplacedReason::UnsupportedHarness, nextest: Some(nextest) };
        }
        let filter = package.as_deref().zip(nextest_target.name.as_deref())
            .map(|(package, binary)| nextest_filter(package, nextest_target.kind, binary, test_name, name_match));
        let nextest = NextestPlacement {
            package,
            target: Some(nextest_target),
            test_name: Some(test_name.to_owned()),
            name_match: Some(name_match),
            filter,
        };
        if nextest.filter.is_some() {
            TestPlacement::Placed(RunnerPlacement::Nextest(nextest))
        } else {
            TestPlacement::Unplaced { reason: UnplacedReason::MissingPackageName, nextest: Some(nextest) }
        }
    }

    /// The placements of the code at `byte` of `site`, and the contexts no
    /// known placement covers.
    pub(super) fn rust_site_placements(&self, site: &UseSite<'_>, byte: u32) -> (Vec<PlacementKey>, Vec<UnresolvedContext>) {
        let file = self.by_path.get(site.path).copied();
        let mut keys = Vec::new();
        if let (Some(file), Some(syntax)) = (file, self.site_syntax(site)) {
            for &module in self.graph.at.get(&(file, syntax.facts.module_at(byte))).map(Vec::as_slice).unwrap_or_default() {
                let krate = &self.graph.crates[self.graph.mods[module].krate];
                keys.extend(krate.targets.iter().map(|&target| PlacementKey { target, module }));
            }
        }
        keys.sort_unstable();
        keys.dedup();
        (keys, self.unresolved_for(file))
    }

    /// The (use, declaration) placement pairs of a same-file lexical binding:
    /// both modules under the same authored route into the file.
    pub(super) fn rust_lexical_pairs(
        &self, site: &UseSite<'_>, use_byte: u32, decl_byte: u32,
    ) -> (Vec<(PlacementKey, PlacementKey)>, Vec<UnresolvedContext>) {
        let file = self.by_path.get(site.path).copied();
        let mut pairs = Vec::new();
        if let (Some(file), Some(syntax)) = (file, self.site_syntax(site)) {
            let at = |byte: u32| self.graph.at.get(&(file, syntax.facts.module_at(byte))).cloned().unwrap_or_default();
            let declared = at(decl_byte);
            for using in at(use_byte) {
                let route = self.route_root(using);
                for &endpoint in declared.iter().filter(|&&endpoint| self.route_root(endpoint) == route) {
                    let krate = &self.graph.crates[self.graph.mods[using].krate];
                    pairs.extend(krate.targets.iter().map(|&target| {
                        (PlacementKey { target, module: using }, PlacementKey { target, module: endpoint })
                    }));
                }
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        (pairs, self.unresolved_for(file))
    }

    /// The module node at which the route through `module` enters its file.
    fn route_root(&self, mut module: usize) -> usize {
        let file = self.graph.mods[module].file;
        while let Some(parent) = self.graph.mods[module].parent
            && self.graph.mods[module].local != 0
            && self.graph.mods[parent].file == file
        {
            module = parent;
        }
        module
    }

    pub(super) fn rust_same_file_route(&self, left: PlacementKey, right: PlacementKey) -> bool {
        left.target == right.target && self.route_root(left.module) == self.route_root(right.module)
    }

    /// A name-only use may bind within its own target, or from another
    /// crate of the package into the library through its crate name.
    pub(super) fn rust_name_only_compatible(&self, using: PlacementKey, endpoint: PlacementKey) -> bool {
        if using.target == endpoint.target {
            return true;
        }
        let (using_crate, endpoint_crate) = (self.graph.mods[using.module].krate, self.graph.mods[endpoint.module].krate);
        using_crate != endpoint_crate
            && self.graph.crates[using_crate].sees_lib
            && self.graph.lib.map(|root| self.graph.mods[root].krate) == Some(endpoint_crate)
    }

    /// The unresolved contexts of a use in input `file` (`None`: a file the
    /// resolver has no input for).
    fn unresolved_for(&self, file: Option<usize>) -> Vec<UnresolvedContext> {
        if !self.cargo_package {
            return vec![UnresolvedContext { target: None, reason: UnplacedReason::NoCargoPackage }];
        }
        let mut unresolved = file.map(|file| self.unresolved_contexts(file)).unwrap_or_default();
        if unresolved.is_empty() && file.is_none_or(|file| !self.graph.at.keys().any(|&(at, _)| at == file)) {
            let reason = if file.is_some_and(|file| self.graph.ambiguous_roots.contains(&file)) {
                UnplacedReason::AmbiguousModuleRoute
            } else {
                UnplacedReason::NoCrateRoot
            };
            unresolved.push(UnresolvedContext { target: None, reason });
        }
        unresolved
    }

    /// The module that holds the declaration `res` names: its own module
    /// for an item, variant or associated item, the parent for a module.
    pub(super) fn endpoint_module(&self, res: &Res) -> Option<usize> {
        match *res {
            Res::Item { module, .. } | Res::Variant { module, .. } | Res::Assoc { module, .. } => Some(module),
            Res::Module(module) => Some(self.graph.mods[module].parent.unwrap_or(module)),
            _ => None,
        }
    }

    /// The placement edges of one use in input `file`, resolved in each
    /// definite module context `contexts` (with the endpoint each proved),
    /// the placements where its own context binds nothing, and those whose
    /// own context decides nothing, beside the ordinary answer `lookup`.
    pub(super) fn scoped_result(
        &self, file: Option<usize>, lookup: Lookup, contexts: Vec<super::ScopedContext>,
    ) -> LookupResult {
        let mut edges = Vec::new();
        let mut absent = Vec::new();
        let mut undecided = Vec::new();
        for (using, endpoint, answer) in contexts {
            let keys = match answer {
                super::ContextAnswer::Missing => Some(&mut absent),
                super::ContextAnswer::Undecided => Some(&mut undecided),
                super::ContextAnswer::Other => None,
            };
            if let Some(keys) = keys {
                let krate = &self.graph.crates[self.graph.mods[using].krate];
                keys.extend(krate.targets.iter().map(|&target| PlacementKey { target, module: using }));
            }
            let Some((target, endpoint)) = endpoint else { continue };
            let (using_crate, endpoint_crate) = (self.graph.mods[using].krate, self.graph.mods[endpoint].krate);
            let using_targets = &self.graph.crates[using_crate].targets;
            if using_crate == endpoint_crate {
                // A same-crate edge never leaves the target it was proven in.
                edges.extend(using_targets.iter().map(|&at| PlacedEdge {
                    using: PlacementKey { target: at, module: using },
                    endpoint: PlacementKey { target: at, module: endpoint },
                    target: target.clone(),
                }));
            } else {
                // A crate-name binding into the package library.
                for &from in using_targets {
                    for &to in &self.graph.crates[endpoint_crate].targets {
                        edges.push(PlacedEdge {
                            using: PlacementKey { target: from, module: using },
                            endpoint: PlacementKey { target: to, module: endpoint },
                            target: target.clone(),
                        });
                    }
                }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        absent.sort_unstable();
        absent.dedup();
        undecided.sort_unstable();
        undecided.dedup();
        LookupResult { lookup, edges, absent, undecided, unresolved: self.unresolved_for(file) }
    }

    /// The checkout-independent identity of `key` (see
    /// [`PlacementIdentity`]).
    pub(super) fn rust_placement_identity(&self, key: PlacementKey) -> PlacementIdentity {
        let target = self.nextest_target(key.target);
        let mut route = Vec::new();
        let mut module = key.module;
        while let Some(parent) = self.graph.mods[module].parent {
            let node = &self.graph.mods[module];
            let decls = &self.facts[self.graph.mods[parent].file].modules[self.graph.mods[parent].local];
            let index = node.decl.and_then(|(_, start)| decls.mods.iter().position(|decl| decl.name_start == start));
            let index = index.expect("a mounted module has its parent's declaration");
            let twin = self.facts[self.graph.mods[parent].file].twin(self.graph.mods[parent].local, index);
            route.push((decls.mods[index].name.clone(), self.paths[node.file].clone(), twin));
            module = parent;
        }
        route.reverse();
        PlacementIdentity { kind: target.kind, name: target.name, root: target.root, route }
    }
}

pub(super) fn unplaced(nextest: Option<NextestPlacement>, reason: UnplacedReason) -> TestPlacementFact {
    TestPlacementFact { key: None, placement: TestPlacement::Unplaced { reason, nextest } }
}

/// `name` (a name key: no raw prefix, NFC) as rustc prints it in a test
/// path: raw exactly when the word is reserved in `edition`. Weak keywords
/// (`union`, `auto`, `default`, `macro_rules`, `raw`, `safe`) print plainly.
fn runtime_identifier(name: &str, edition: RustEdition) -> String {
    let strict = matches!(
        name,
        "as" | "break" | "const" | "continue" | "else" | "enum" | "extern" | "false" | "fn" | "for" | "if" | "impl"
            | "in" | "let" | "loop" | "match" | "mod" | "move" | "mut" | "pub" | "ref" | "return" | "static"
            | "struct" | "trait" | "true" | "type" | "unsafe" | "use" | "where" | "while" | "abstract" | "become"
            | "box" | "do" | "final" | "macro" | "override" | "priv" | "typeof" | "unsized" | "virtual" | "yield"
    );
    let since_2018 = edition >= RustEdition::Rust2018 && matches!(name, "async" | "await" | "dyn" | "try");
    let since_2024 = edition >= RustEdition::Rust2024 && name == "gen";
    if strict || since_2018 || since_2024 { format!("r#{name}") } else { name.to_owned() }
}

/// The nextest filterset selecting `test_name` (exactly, or as an `rstest`
/// family with its `::` descendants) in one package target.
pub(crate) fn nextest_filter(package: &str, kind: CargoTargetKind, binary: &str, test_name: &str, name_match: NameMatch) -> String {
    let test = match name_match {
        NameMatch::Exact => format!("test(={})", exact_argument(test_name)),
        NameMatch::Prefix => format!("test(/^{}($|::)/)", regex_argument(test_name)),
    };
    format!("package(={}) & kind({}) & binary(={}) & {test}", exact_argument(package), kind.as_str(), exact_argument(binary))
}

/// The nextest filterset selecting every test of one package target: a
/// whole-binary lead.
pub(crate) fn nextest_binary_filter(package: &str, kind: CargoTargetKind, binary: &str) -> String {
    format!("package(={}) & kind({}) & binary(={})", exact_argument(package), kind.as_str(), exact_argument(binary))
}

/// `value` as the text of a nextest `=` matcher. The parser ends the text
/// at `,` or `)`, reads `\` escapes, and trims surrounding whitespace, so
/// those characters (and controls) are escaped, and leading or trailing
/// whitespace is written as a Unicode escape.
fn exact_argument(value: &str) -> String {
    let lead = value.len() - value.trim_start().len();
    let trail = value.len() - value.trim_end().len();
    let mut out = String::with_capacity(value.len());
    for (at, c) in value.char_indices() {
        let edge = at < lead || at >= value.len() - trail;
        match c {
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            ')' => out.push_str("\\)"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || (edge && c.is_whitespace()) => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// `value` as a regex literal inside nextest's `/…/` delimiters.
fn regex_argument(value: &str) -> String {
    regex_syntax::escape(value).replace('/', "\\/")
}

#[cfg(test)]
mod tests;
