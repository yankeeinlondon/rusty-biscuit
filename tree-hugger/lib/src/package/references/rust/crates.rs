//! Crate roots of a Cargo package and the module tree each one reaches.
//!
//! Roots follow Cargo's target rules: the library (`[lib] path`, else
//! `src/lib.rs`), binaries (`[[bin]]`, `src/main.rs`, `src/bin/*.rs`,
//! `src/bin/*/main.rs`), integration tests, examples and benches (each
//! `dir/*.rs` and `dir/*/main.rs`), plus the selected build script. Explicit
//! targets claim names and paths within their kind before automatic discovery.
//! Ambiguous inferred paths cannot mount a crate. Only captured sources can
//! supply modules, but unavailable sources still participate in root selection.
//! One file can supply separate modules within and across selected crates.
//! An inline path redirects child files without changing the module's position.
//!
//! Each selected root also keeps the Cargo targets it builds
//! ([`TargetDescriptor`]): explicit targets that share a root file stay
//! distinct targets of one crate, so test placement can tell them apart
//! without adding graph nodes or ambiguity to ordinary resolution.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use super::facts::{FileFacts, ModFacts, ModulePath, Vis};
use crate::blast_radius::UnplacedReason;
use crate::package::manifest::{CargoBuildScript, CargoManifest, CargoTarget, CargoTargetKind, RustEdition};
use crate::package::references::inventory::CARGO_TARGET_DIRS;
use crate::package::references::resolver::ResolutionLimit;

/// What a `mod` item reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Child {
    Mod(usize),
    Limit(ResolutionLimit),
}

#[derive(Debug, Clone)]
pub(super) struct ModNode {
    pub krate: usize,
    pub parent: Option<usize>,
    /// Closest activation gate on this placement. Callers inside that
    /// subtree share every gate needed for it to exist.
    pub gated_by: Option<usize>,
    /// Whether this scope inherits implicit preludes.
    pub implicit_prelude: bool,
    /// The input holding the module.
    pub file: usize,
    /// Its index in that input's [`FileFacts::modules`].
    pub local: usize,
    /// Reached through a limited edge. Retained to find possible mounts,
    /// without publishing this position as a binding.
    pub possible: bool,
    /// The declaring `mod` item's input and name start; `None` for a root.
    pub decl: Option<(usize, u32)>,
    /// By name, each with whether its `mod` item is conditional, and its
    /// visibility.
    pub children: BTreeMap<String, Vec<(Child, bool, Vis)>>,
    dir: ModuleDirectory,
}

#[derive(Debug, Clone)]
enum ModuleDirectory {
    Definite(PathBuf),
    Possible(Vec<PathBuf>),
}

impl ModuleDirectory {
    fn paths(&self) -> &[PathBuf] {
        match self {
            Self::Definite(path) => std::slice::from_ref(path),
            Self::Possible(paths) => paths,
        }
    }

    fn join(&self, suffix: &Path) -> Self {
        if suffix.is_absolute() {
            return Self::Definite(suffix.to_path_buf());
        }
        match self {
            Self::Definite(path) => Self::Definite(path.join(suffix)),
            Self::Possible(paths) => Self::Possible(paths.iter().map(|path| path.join(suffix)).collect()),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct CrateRoot {
    pub root: usize,
    pub edition: RustEdition,
    /// Whether the package's library is reachable by its crate name.
    pub sees_lib: bool,
    /// The Cargo targets built from this root, as indices into
    /// [`Graph::targets`]; empty for a build script.
    pub targets: Vec<usize>,
}

/// One Cargo target built from a selected root, with Cargo's defaults
/// applied to omitted settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TargetDescriptor {
    pub kind: CargoTargetKind,
    /// The target name as Cargo spells it (a library's with `-` replaced);
    /// `None` when it would come from a missing package name.
    pub name: Option<String>,
    pub test: bool,
    pub harness: bool,
    /// The features Cargo requires to build it (none for a library).
    pub required_features: Vec<String>,
    pub proc_macro: bool,
}

impl TargetDescriptor {
    fn declared(target: &CargoTarget, name: Option<String>) -> Self {
        Self {
            kind: target.kind,
            name,
            test: target.test,
            harness: target.harness,
            required_features: target.effective_required_features().to_vec(),
            proc_macro: target.proc_macro,
        }
    }

    /// A conventionally discovered target: Cargo builds every kind but an
    /// example or a bench for `cargo test`.
    fn inferred(kind: CargoTargetKind, name: Option<String>) -> Self {
        Self {
            kind,
            name,
            test: !matches!(kind, CargoTargetKind::Example | CargoTargetKind::Bench),
            harness: true,
            required_features: Vec::new(),
            proc_macro: false,
        }
    }
}

/// A route that may mount `file` in crate `krate` but was not followed: a
/// competing or recursive module declaration, or a conditional path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LimitedMount {
    pub krate: usize,
    pub file: usize,
    pub reason: UnplacedReason,
}

#[derive(Debug, Default)]
pub(super) struct Graph {
    pub crates: Vec<CrateRoot>,
    /// Every selected Cargo target; see [`CrateRoot::targets`].
    pub targets: Vec<TargetDescriptor>,
    /// `package.name` as written.
    pub package_name: Option<String>,
    /// Module routes into a file that no placement follows, per crate.
    pub limited_mounts: Vec<LimitedMount>,
    pub mods: Vec<ModNode>,
    /// Module nodes by `(input, local module)`.
    pub at: HashMap<(usize, usize), Vec<usize>>,
    /// The library's crate name, and its root module when the library's
    /// root file was captured.
    pub lib_name: Option<String>,
    pub lib: Option<usize>,
    /// Inputs with a possible placement omitted by a competing or recursive
    /// module declaration.
    pub ambiguous: HashSet<usize>,
    /// Crates where an omitted authored module placement can add trait impls.
    pub unmodeled_trait_crates: HashSet<usize>,
    /// Inputs that could not be selected uniquely as conventional targets.
    pub ambiguous_roots: HashSet<usize>,
    /// An authored module may use an expansion or an unmodeled path.
    pub may_reach_unmounted: bool,
    /// An expansion budget stopped traversal before every placement was known.
    pub incomplete: bool,
}

impl Graph {
    pub(super) fn is_ancestor_or_self(&self, ancestor: usize, mut module: usize) -> bool {
        loop {
            if module == ancestor {
                return true;
            }
            match self.mods[module].parent {
                Some(parent) => module = parent,
                None => return false,
            }
        }
    }

    pub(super) fn root_of(&self, module: usize) -> usize {
        self.crates[self.mods[module].krate].root
    }

    pub(super) fn edition_of(&self, module: usize) -> RustEdition {
        self.crates[self.mods[module].krate].edition
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum RootKind {
    Library,
    Target,
    BuildScript,
}

/// A root to mount. Inputs with the same path, kind and edition share one
/// crate in the graph and merge their targets.
struct RootInput {
    path: Vec<String>,
    kind: RootKind,
    edition: RustEdition,
    targets: Vec<TargetDescriptor>,
}

/// Selects among the snapshot's package-relative source paths. Explicit path
/// claims survive even when the selected source cannot supply a module.
fn roots(
    manifest: &CargoManifest,
    edition: RustEdition,
    library_name: Option<&str>,
    relative: &[Vec<String>],
    ambiguous: &mut HashSet<Vec<String>>,
) -> Vec<RootInput> {
    let Some(package) = &manifest.package else { return Vec::new() };
    let listed: HashSet<&[String]> = relative.iter().map(Vec::as_slice).collect();
    let exists = |path: &[String]| listed.contains(path);
    let mut out: Vec<RootInput> = Vec::new();
    let add = |path: Vec<String>, kind, edition, target: Option<TargetDescriptor>, out: &mut Vec<RootInput>| {
        if !exists(&path) {
            return;
        }
        let at = match out.iter().position(|root| root.path == path && root.kind == kind && root.edition == edition) {
            Some(at) => at,
            None => {
                out.push(RootInput { path, kind, edition, targets: Vec::new() });
                out.len() - 1
            }
        };
        if let Some(target) = target
            && !out[at].targets.contains(&target)
        {
            out[at].targets.push(target);
        }
    };
    let default_lib = split("src/lib.rs");
    let lib = manifest.lib.as_ref();
    let library = if let Some(path) = lib.and_then(|lib| lib.path.as_deref()) {
        Some(split(path))
    } else if (lib.is_some() || package.autolib) && exists(&default_lib) {
        Some(default_lib)
    } else if lib.is_some() && edition == RustEdition::Rust2015 {
        library_name.map(|name| vec!["src".to_owned(), format!("{name}.rs")]).filter(|path| exists(path))
    } else {
        None
    };
    let has_library = library.is_some();
    if let Some(path) = library {
        let name = library_name.map(str::to_owned);
        let target = match lib {
            Some(lib) => TargetDescriptor::declared(lib, name),
            None => TargetDescriptor::inferred(CargoTargetKind::Lib, name),
        };
        add(path, RootKind::Library, lib.and_then(|lib| lib.edition).unwrap_or(edition), Some(target), &mut out);
    }
    let kinds = [
        (manifest.bins.as_deref(), package.autobins),
        (manifest.tests.as_deref(), package.autotests),
        (manifest.examples.as_deref(), package.autoexamples),
        (manifest.benches.as_deref(), package.autobenches),
    ];
    let target_kinds = [CargoTargetKind::Bin, CargoTargetKind::Test, CargoTargetKind::Example, CargoTargetKind::Bench];
    for (((declared, auto), dir), target_kind) in kinds.into_iter().zip(CARGO_TARGET_DIRS).zip(target_kinds) {
        let discover = auto.unwrap_or(edition != RustEdition::Rust2015 || declared.is_none());
        let declared = declared.unwrap_or_default();
        let prefix = split(dir);
        let mut inferred: BTreeMap<&str, Vec<&Vec<String>>> = BTreeMap::new();
        for path in relative {
            let name = if dir == "src/bin" && path == &["src", "main.rs"] {
                package.name.as_deref()
            } else {
                match path.strip_prefix(prefix.as_slice()) {
                    Some([file]) if !file.starts_with('.') => file.strip_suffix(".rs"),
                    Some([dir, main]) if !dir.starts_with('.') && main == "main.rs" => Some(dir.as_str()),
                    _ => None,
                }
            };
            if let Some(name) = name {
                inferred.entry(name).or_default().push(path);
            }
        }
        let mut claimed_names = HashSet::new();
        let mut claimed_paths = HashSet::new();
        // A declared target's selected path, its edition and its settings.
        type Choice<'a> = (Vec<String>, RustEdition, &'a CargoTarget);
        let mut explicit: BTreeMap<&str, Vec<Choice<'_>>> = BTreeMap::new();
        let mut unresolved_bins = HashSet::new();
        for target in declared {
            let Some(name) = target.name.as_deref() else { continue };
            claimed_names.insert(name);
            let matching = inferred.get(name).map(Vec::as_slice).unwrap_or_default();
            let selected = if let Some(path) = target.path.as_deref() {
                let path = split(path);
                claimed_paths.insert(path.clone());
                Some(path)
            } else if let [path] = matching {
                Some((*path).clone())
            } else {
                // Cargo still accepts certain edition-2015 layouts when
                // name-based inference has no unique answer.
                let legacy = (edition == RustEdition::Rust2015)
                    .then(|| legacy_target_path(dir, name, has_library, &exists)).flatten();
                if legacy.is_none() {
                    ambiguous.extend(matching.iter().map(|path| (*path).clone()));
                    if dir == "src/bin" {
                        unresolved_bins.insert(name);
                    }
                }
                legacy
            };
            if let Some(path) = selected {
                explicit.entry(name).or_default().push((path, target.edition.unwrap_or(edition), target));
            }
        }
        // Cargo can discard an uninferable example, test, or benchmark
        // before checking for duplicate names. An uninferable bin is an error.
        for (name, mut choices) in explicit {
            if choices.len() == 1 && !unresolved_bins.contains(name) {
                let (path, target_edition, target) = choices.pop().expect("one selected path");
                let descriptor = TargetDescriptor::declared(target, Some(name.to_owned()));
                add(path, RootKind::Target, target_edition, Some(descriptor), &mut out);
            } else {
                ambiguous.extend(choices.into_iter().map(|(path, _, _)| path));
            }
        }
        if discover {
            for (name, paths) in inferred {
                if claimed_names.contains(name) {
                    continue;
                }
                let mut paths = paths.into_iter().filter(|path| !claimed_paths.contains(*path));
                if let Some(first) = paths.next() {
                    if let Some(second) = paths.next() {
                        ambiguous.extend([first.clone(), second.clone()]);
                        ambiguous.extend(paths.cloned());
                    } else {
                        let descriptor = TargetDescriptor::inferred(target_kind, Some(name.to_owned()));
                        add(first.clone(), RootKind::Target, edition, Some(descriptor), &mut out);
                    }
                }
            }
        }
    }
    let build = match &package.build {
        CargoBuildScript::Conventional => Some("build.rs"),
        CargoBuildScript::Path(path) => Some(path.as_str()),
        CargoBuildScript::Disabled | CargoBuildScript::Unsupported(_) => None,
    };
    if let Some(path) = build {
        add(split(path), RootKind::BuildScript, edition, None, &mut out);
    }
    out
}

fn legacy_target_path(dir: &str, name: &str, has_library: bool, exists: &impl Fn(&[String]) -> bool) -> Option<Vec<String>> {
    match dir {
        "src/bin" => {
            let named = vec!["src".to_owned(), format!("{name}.rs")];
            if !has_library && exists(&named) {
                return Some(named);
            }
            ["src/main.rs", "src/bin/main.rs"].into_iter().map(split).find(|path| exists(path))
        }
        "benches" if name == "bench" => {
            let path = split("src/bench.rs");
            exists(&path).then_some(path)
        }
        _ => None,
    }
}

fn split(path: &str) -> Vec<String> {
    normalize_parts(path.split(['/', '\\']).map(str::to_string))
}

fn normalize_parts(parts: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in parts {
        match part.as_str() {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    out
}

/// `path` with `.` and `..` folded lexically.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The module trees of every crate root of `manifest`.
pub(super) fn build(
    manifest: &CargoManifest,
    edition: RustEdition,
    scope_root: &Path,
    paths: &[&Path],
    facts: &[std::sync::Arc<FileFacts>],
    listed_paths: impl Iterator<Item = impl AsRef<Path>>,
) -> Graph {
    let by_path: HashMap<PathBuf, usize> = paths.iter().enumerate().map(|(at, path)| (normalize(path), at)).collect();
    let mut relative: Vec<Vec<String>> = listed_paths
        .filter_map(|path| {
            let relative = path.as_ref().strip_prefix(scope_root).ok()?;
            relative.components().map(|part| part.as_os_str().to_str().map(str::to_owned)).collect()
        })
        .collect();
    relative.sort_unstable();
    relative.dedup();
    let mut graph = Graph::default();
    let package_name = manifest.package.as_ref().and_then(|package| package.name.clone());
    let lib_name = manifest
        .lib
        .as_ref()
        .and_then(|lib| lib.name.clone())
        .or(package_name)
        .map(|name| name.replace('-', "_"));
    graph.lib_name = lib_name;
    graph.package_name = manifest.package.as_ref().and_then(|package| package.name.clone());
    let by_relative = |path: &[String]| {
        let mut full = scope_root.to_path_buf();
        full.extend(path);
        by_path.get(&normalize(&full)).copied()
    };
    let mut ambiguous = HashSet::new();
    let mut cycle_roots = HashSet::new();
    let mut limited_path_crates = HashSet::new();
    let selected = roots(manifest, edition, graph.lib_name.as_deref(), &relative, &mut ambiguous);
    graph.ambiguous_roots.extend(ambiguous.iter().filter_map(|path| by_relative(path)));
    // A chain that mounts its next file twice doubles the number of
    // placements at every step. Allow every ordinary module and bound
    // the additional work needed by repeated placements.
    let module_budget = facts.iter().map(|file| file.modules.len()).sum::<usize>().saturating_add(4096);
    let has_trait_impl = |module: &ModFacts| module.impls.iter().any(|block| block.trait_path.is_some());
    enum Visit {
        Enter(usize),
        LeaveExternal(usize),
    }
    for RootInput { path, kind, edition, targets } in selected {
        let Some(file) = by_relative(&path) else { continue };
        let krate = graph.crates.len();
        let dir = ModuleDirectory::Definite(paths[file].parent().map(Path::to_path_buf).unwrap_or_default());
        let implicit_prelude = !facts[file].modules[0].no_implicit_prelude;
        let gated_by = facts[file].modules[0].inner_cfg.then_some(graph.mods.len());
        let root = push(&mut graph, ModNode {
            krate, parent: None, gated_by, implicit_prelude, file, local: 0, possible: false, decl: None, children: BTreeMap::new(), dir,
        });
        let first_target = graph.targets.len();
        graph.targets.extend(targets);
        let targets = (first_target..graph.targets.len()).collect();
        graph.crates.push(CrateRoot { root, edition, sees_lib: kind == RootKind::Target, targets });
        if kind == RootKind::Library {
            graph.lib = Some(root);
        }
        let mut pending = vec![Visit::Enter(root)];
        let mut ancestry = HashMap::new();
        let mut path_alternatives = 0usize;
        while let Some(visit) = pending.pop() {
            let module = match visit {
                Visit::Enter(module) => module,
                Visit::LeaveExternal(file) => {
                    ancestry.remove(&file);
                    continue;
                }
            };
            let node = graph.mods[module].clone();
            if node.local == 0 {
                ancestry.insert(node.file, module);
                pending.push(Visit::LeaveExternal(node.file));
            }
            let declared = &facts[node.file].modules[node.local];
            graph.may_reach_unmounted |= declared.has_item_macro;
            // A top-level literal path skips a regular module file's stem.
            let file_dir = ModuleDirectory::Definite(paths[node.file].parent().map(Path::to_path_buf).unwrap_or_default());
            let literal_base = if node.local == 0 { &file_dir } else { &node.dir };
            for decl in &declared.mods {
                let inline_path = decl.inline.map(|local| {
                    decl.path.clone().followed_by(facts[node.file].modules[local].inner_path.clone())
                });
                let path = inline_path.as_ref().unwrap_or(&decl.path);
                // Nested redirects can grow the set of possible directories
                // even when they create no extra module nodes.
                let ordinary_candidates = if decl.inline.is_some() { 1 } else { 2 };
                let conventional_count = node.dir.paths().len().saturating_mul(ordinary_candidates);
                let literal_count = |path: &str| if Path::new(path).is_absolute() { 1 } else { literal_base.paths().len() };
                let candidates = match path {
                    ModulePath::Conventional => conventional_count,
                    ModulePath::Literal(path) => literal_count(path),
                    ModulePath::Conditional { paths, conventional } => paths.iter().fold(
                        if *conventional { conventional_count } else { 0 },
                        |count, path| count.saturating_add(literal_count(path)),
                    ),
                    ModulePath::Limited => 0,
                };
                path_alternatives = path_alternatives.saturating_add(candidates.saturating_sub(ordinary_candidates));
                if graph.mods.len() - root >= module_budget || path_alternatives > module_budget {
                    graph.incomplete = true;
                    return graph;
                }
                let child = match decl.inline {
                    Some(local) => {
                        let dir = match path {
                            ModulePath::Conventional => node.dir.join(Path::new(&decl.name)),
                            ModulePath::Literal(path) => literal_base.join(Path::new(path)),
                            ModulePath::Conditional { paths, conventional } => {
                                let mut possible = Vec::new();
                                if *conventional {
                                    possible.extend(node.dir.join(Path::new(&decl.name)).paths().iter().cloned());
                                }
                                for path in paths {
                                    possible.extend(literal_base.join(Path::new(path)).paths().iter().cloned());
                                }
                                possible.sort_unstable();
                                possible.dedup();
                                ModuleDirectory::Possible(possible)
                            }
                            ModulePath::Limited => ModuleDirectory::Possible(Vec::new()),
                        };
                        let gated_by = (decl.cfg || facts[node.file].modules[local].inner_cfg)
                            .then_some(graph.mods.len()).or(node.gated_by);
                        let child = push(&mut graph, ModNode {
                            krate,
                            parent: Some(module),
                            gated_by,
                            implicit_prelude: node.implicit_prelude && !decl.no_implicit_prelude
                                && !facts[node.file].modules[local].no_implicit_prelude,
                            file: node.file,
                            local,
                            possible: node.possible,
                            decl: Some((node.file, decl.name_start)),
                            children: BTreeMap::new(),
                            dir,
                        });
                        pending.push(Visit::Enter(child));
                        Child::Mod(child)
                    }
                    None => {
                        let (possible, candidates) = external_candidates(&node.dir, literal_base, &decl.name, path);
                        let mut hits: Vec<(usize, bool)> = candidates.iter().filter_map(|(candidate, path_loaded)| {
                            by_path.get(&normalize(candidate)).map(|&file| (file, *path_loaded))
                        }).collect();
                        hits.sort_unstable();
                        hits.dedup();
                        if !possible && hits.len() > 1 {
                            graph.ambiguous.extend(hits.iter().map(|&(file, _)| file));
                            graph.limited_mounts.extend(hits.iter().map(|&(file, _)| LimitedMount {
                                krate, file, reason: UnplacedReason::AmbiguousModuleRoute,
                            }));
                            if hits.iter().any(|&(file, _)| facts[file].modules.iter().any(has_trait_impl)) {
                                graph.unmodeled_trait_crates.insert(node.krate);
                            }
                            Child::Limit(ResolutionLimit::AmbiguousModuleRoute)
                        } else {
                            if possible && candidates.is_empty() {
                                graph.may_reach_unmounted = true;
                                limited_path_crates.insert(node.krate);
                            }
                            let mut child = Child::Limit(if possible {
                                ResolutionLimit::ConditionalDeclaration
                            } else {
                                ResolutionLimit::ModuleNotInTree
                            });
                            let possible_mount = possible || node.possible;
                            for (file, path_loaded) in hits {
                                if let Some(&ancestor) = ancestry.get(&file) {
                                    cycle_roots.insert(ancestor);
                                    graph.limited_mounts.push(LimitedMount { krate, file, reason: UnplacedReason::AmbiguousModuleRoute });
                                    graph.may_reach_unmounted = true;
                                    if !possible {
                                        child = Child::Limit(ResolutionLimit::AmbiguousModuleRoute);
                                    }
                                    continue;
                                }
                                if graph.mods.len() - root >= module_budget {
                                    graph.incomplete = true;
                                    return graph;
                                }
                                let path = paths[file];
                                let dir = external_directory(path, path_loaded, &facts[file].modules[0].inner_path);
                                let gated_by = (decl.cfg || facts[file].modules[0].inner_cfg)
                                    .then_some(graph.mods.len()).or(node.gated_by);
                                let mounted = push(&mut graph, ModNode {
                                    krate,
                                    parent: Some(module),
                                    gated_by,
                                    implicit_prelude: node.implicit_prelude && !decl.no_implicit_prelude
                                        && !facts[file].modules[0].no_implicit_prelude,
                                    file,
                                    local: 0,
                                    possible: possible_mount,
                                    decl: Some((node.file, decl.name_start)),
                                    children: BTreeMap::new(),
                                    dir,
                                });
                                if !possible {
                                    child = Child::Mod(mounted);
                                }
                                pending.push(Visit::Enter(mounted));
                            }
                            child
                        }
                    }
                };
                let cfg = decl.cfg || matches!(child, Child::Mod(at) if graph.mods[at].gated_by == Some(at));
                graph.mods[module].children.entry(decl.name.clone()).or_default().push((child, cfg, decl.vis.clone()));
            }
        }
    }
    // Descendants of a recursive placement can also have missing contexts.
    // A node's parent always precedes it.
    for (at, node) in graph.mods.iter().enumerate() {
        if cycle_roots.contains(&at) || node.parent.is_some_and(|parent| cycle_roots.contains(&parent)) {
            cycle_roots.insert(at);
            graph.ambiguous.insert(node.file);
            if has_trait_impl(&facts[node.file].modules[node.local]) {
                graph.unmodeled_trait_crates.insert(node.krate);
            }
        }
    }
    if !limited_path_crates.is_empty() && facts.iter().any(|facts| facts.modules.iter().any(has_trait_impl)) {
        // A child with an unknown source can supply trait defaults even
        // when its impl has no authored member or is already mounted elsewhere.
        graph.unmodeled_trait_crates.extend(limited_path_crates);
    }
    graph
}

fn external_candidates(
    dir: &ModuleDirectory, literal_base: &ModuleDirectory, name: &str, path: &ModulePath,
) -> (bool, Vec<(PathBuf, bool)>) {
    let conventional = || {
        dir.paths().iter().flat_map(|dir| {
            [(dir.join(format!("{name}.rs")), false), (dir.join(name).join("mod.rs"), false)]
        }).collect::<Vec<_>>()
    };
    match path {
        ModulePath::Conventional => (matches!(dir, ModuleDirectory::Possible(_)), conventional()),
        ModulePath::Literal(path) => {
            let path = literal_base.join(Path::new(path));
            (matches!(path, ModuleDirectory::Possible(_)), path.paths().iter().map(|path| (path.clone(), true)).collect())
        }
        ModulePath::Conditional { paths, conventional: include_conventional } => {
            let mut candidates = if *include_conventional { conventional() } else { Vec::new() };
            for path in paths {
                candidates.extend(literal_base.join(Path::new(path)).paths().iter().map(|path| (path.clone(), true)));
            }
            (true, candidates)
        }
        ModulePath::Limited => (true, Vec::new()),
    }
}

fn external_directory(path: &Path, path_loaded: bool, inner_path: &ModulePath) -> ModuleDirectory {
    let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
    if path_loaded || path.file_name().is_some_and(|name| name == "mod.rs") {
        return ModuleDirectory::Definite(parent);
    }
    // An inner path cannot replace the loaded file. Its presence gives
    // the file directory ownership.
    let stem = || parent.join(path.file_stem().unwrap_or_default());
    match inner_path {
        ModulePath::Conventional => ModuleDirectory::Definite(stem()),
        ModulePath::Literal(_) | ModulePath::Conditional { conventional: false, .. } => ModuleDirectory::Definite(parent),
        ModulePath::Conditional { .. } | ModulePath::Limited => ModuleDirectory::Possible(vec![stem(), parent]),
    }
}

fn push(graph: &mut Graph, node: ModNode) -> usize {
    let at = graph.mods.len();
    if node.possible {
        graph.ambiguous.insert(node.file);
        let mount = LimitedMount { krate: node.krate, file: node.file, reason: UnplacedReason::ConditionalModulePath };
        if !graph.limited_mounts.contains(&mount) {
            graph.limited_mounts.push(mount);
        }
    } else {
        graph.at.entry((node.file, node.local)).or_default().push(at);
    }
    graph.mods.push(node);
    at
}
