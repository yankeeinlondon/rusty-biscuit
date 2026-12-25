//! Name and path lookup in the module trees: a module's own declarations
//! and named imports, then its globs (followed through other modules with a
//! visited set, so glob cycles terminate), with visibility checked at every
//! hop. Unqualified paths in a body start in the innermost block. A
//! definite binding shadows outer scopes and same-scope globs in its own
//! namespace. A gated binding leaves lower-priority candidates visible.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

use super::facts::{self, ItemKind, MemberKind, ModFacts, UseEntry, UseKind, Vis, ANY, TYPE, VALUE};
use super::{Applicability, Argument, Cand, ExternTrail, ImplMember, ImplSite, Res, RustResolver, StandardPointer};
use crate::package::manifest::RustEdition;
use crate::package::references::resolver::{ResolutionLimit, RouteKind, RouteStep};

/// Hops a lookup may follow before it gives up.
const MAX_DEPTH: usize = 48;

/// The `from` module of a lookup made by another crate of another package:
/// only `pub` is visible to it. No module has this index.
pub(super) const FOREIGN: usize = usize::MAX;

/// Memoized [`RustResolver::bindings`] answers by `(module, name, from)`.
pub(super) type Memo = HashMap<(usize, String, usize), Vec<Cand>>;

type MemoKey = (usize, String, usize);
type BlockPath = (usize, u32);

enum ScopeLookup {
    Namespace(u8),
    Traits,
}

fn definitely_bound(candidates: &[Cand]) -> u8 {
    candidates.iter().filter(|candidate| !candidate.cfg && candidate.res != Res::OpaqueGlob)
        .fold(0, |namespaces, candidate| namespaces | candidate.ns)
}

fn prelude_base(module: &str) -> &str {
    match module {
        "legacy edition prelude" | "2021 edition prelude" => "edition prelude",
        "legacy core edition prelude" | "2021 core edition prelude" => "core edition prelude",
        _ => module,
    }
}

fn prelude_exports(module: &str, name: &str) -> bool {
    let edition = match module {
        "legacy edition prelude" | "legacy core edition prelude" => 2015,
        "2021 edition prelude" | "2021 core edition prelude" => 2021,
        _ => return true,
    };
    match name {
        "FromIterator" | "TryFrom" | "TryInto" => edition >= 2021,
        "Future" | "IntoFuture" => edition >= 2024,
        _ => true,
    }
}

fn edition_prelude(edition: RustEdition, std: bool) -> &'static str {
    match (edition, std) {
        (RustEdition::Rust2015 | RustEdition::Rust2018, true) => "legacy edition prelude",
        (RustEdition::Rust2015 | RustEdition::Rust2018, false) => "legacy core edition prelude",
        (RustEdition::Rust2021, true) => "2021 edition prelude",
        (RustEdition::Rust2021, false) => "2021 core edition prelude",
        (RustEdition::Rust2024, true) => "edition prelude",
        (RustEdition::Rust2024, false) => "core edition prelude",
    }
}

/// Recognize open method surfaces as traits rather than enumerating their
/// methods. An upgrade can add defaults to these traits.
fn standard_trait(module: &str, name: &str) -> Option<&'static str> {
    match (module, name) {
        ("iter" | "edition prelude" | "core edition prelude", "Iterator") => Some("Iterator"),
        ("iter" | "edition prelude" | "core edition prelude", "DoubleEndedIterator") => Some("DoubleEndedIterator"),
        ("iter" | "edition prelude" | "core edition prelude", "ExactSizeIterator") => Some("ExactSizeIterator"),
        ("iter" | "edition prelude" | "core edition prelude", "IntoIterator") => Some("IntoIterator"),
        ("iter" | "edition prelude" | "core edition prelude", "Extend") => Some("Extend"),
        ("future" | "edition prelude" | "core edition prelude", "Future") => Some("Future"),
        ("future" | "edition prelude" | "core edition prelude", "IntoFuture") => Some("IntoFuture"),
        ("clone" | "edition prelude" | "core edition prelude", "Clone") => Some("Clone"),
        ("borrow" | "edition prelude", "ToOwned") => Some("ToOwned"),
        ("string" | "edition prelude", "ToString") => Some("ToString"),
        ("fmt", "Display") => Some("Display"),
        ("convert" | "edition prelude" | "core edition prelude", "AsRef") => Some("AsRef"),
        ("convert" | "edition prelude" | "core edition prelude", "AsMut") => Some("AsMut"),
        ("convert" | "edition prelude" | "core edition prelude", "From") => Some("From"),
        ("convert" | "edition prelude" | "core edition prelude", "Into") => Some("Into"),
        ("convert" | "edition prelude" | "core edition prelude", "TryFrom") => Some("TryFrom"),
        ("convert" | "edition prelude" | "core edition prelude", "TryInto") => Some("TryInto"),
        ("default" | "edition prelude" | "core edition prelude", "Default") => Some("Default"),
        ("cmp" | "edition prelude" | "core edition prelude", "PartialEq") => Some("PartialEq"),
        ("cmp" | "edition prelude" | "core edition prelude", "PartialOrd") => Some("PartialOrd"),
        ("cmp" | "edition prelude" | "core edition prelude", "Ord") => Some("Ord"),
        ("ops", "Deref") => Some("Deref"),
        ("ops", "DerefMut") => Some("DerefMut"),
        _ => None,
    }
}

pub(super) fn blanket_conversion_trait(name: &str) -> Option<&'static str> {
    match name {
        "from" => Some("From"),
        "into" => Some("Into"),
        "try_from" => Some("TryFrom"),
        "try_into" => Some("TryInto"),
        _ => None,
    }
}

/// What a recognized trait can supply before the inherent candidate.
/// `None` means the trait's whole method surface is opaque.
pub(super) fn standard_trait_method(trait_name: &str, name: &str) -> Option<Option<facts::MethodReceiver>> {
    use facts::MethodReceiver::{Mutable, Shared, Value};
    match trait_name {
        "Clone" => Some(match name {
            "clone" => Some(Shared),
            "clone_from" => Some(Mutable),
            _ => None,
        }),
        "ToOwned" => Some(match name {
            "to_owned" | "clone_into" => Some(Shared),
            _ => None,
        }),
        "Display" => Some((name == "fmt").then_some(Shared)),
        "ToString" => Some((name == "to_string").then_some(Shared)),
        "AsRef" => Some((name == "as_ref").then_some(Shared)),
        "AsMut" => Some((name == "as_mut").then_some(Mutable)),
        "Into" => Some((name == "into").then_some(Value)),
        "TryInto" => Some((name == "try_into").then_some(Value)),
        "IntoFuture" => Some((name == "into_future").then_some(Value)),
        "Future" => Some((name == "poll").then(|| facts::MethodReceiver::Explicit("Pin<&mut Self>".to_owned()))),
        "From" | "TryFrom" | "Default" => Some(None),
        "PartialEq" => Some(matches!(name, "eq" | "ne").then_some(Shared)),
        "PartialOrd" => Some(matches!(name, "partial_cmp" | "lt" | "le" | "gt" | "ge").then_some(Shared)),
        "Ord" => Some(match name {
            "cmp" => Some(Shared),
            "min" | "max" | "clamp" => Some(Value),
            _ => None,
        }),
        "Deref" => Some((name == "deref").then_some(Shared)),
        "DerefMut" => Some((name == "deref_mut").then_some(Mutable)),
        _ => None,
    }
}

/// Standard identities needed for written receivers and method competition.
fn standard_member(module: &str, name: &str) -> Option<Res> {
    match (module, name) {
        ("std" | "alloc", "boxed") => Some(Res::StandardModule("boxed")),
        ("std" | "alloc", "rc") => Some(Res::StandardModule("rc")),
        ("std" | "alloc", "sync") => Some(Res::StandardModule("sync")),
        ("std" | "core", "iter") => Some(Res::StandardModule("iter")),
        ("std" | "core", "future") => Some(Res::StandardModule("future")),
        ("std" | "core", "ops") => Some(Res::StandardModule("ops")),
        ("std" | "core", "clone") => Some(Res::StandardModule("clone")),
        ("std" | "core", "convert") => Some(Res::StandardModule("convert")),
        ("std" | "core", "cmp") => Some(Res::StandardModule("cmp")),
        ("std" | "core", "fmt") => Some(Res::StandardModule("fmt")),
        ("std" | "core", "default") => Some(Res::StandardModule("default")),
        ("std" | "alloc", "borrow") => Some(Res::StandardModule("borrow")),
        ("std" | "alloc", "string") => Some(Res::StandardModule("string")),
        ("std", "prelude") => Some(Res::StandardModule("std prelude")),
        ("core", "prelude") => Some(Res::StandardModule("core prelude")),
        ("std prelude", "v1" | "rust_2015" | "rust_2018") => Some(Res::StandardModule("legacy edition prelude")),
        ("core prelude", "v1" | "rust_2015" | "rust_2018") => Some(Res::StandardModule("legacy core edition prelude")),
        ("std prelude", "rust_2021") => Some(Res::StandardModule("2021 edition prelude")),
        ("core prelude", "rust_2021") => Some(Res::StandardModule("2021 core edition prelude")),
        ("std prelude", "rust_2024") => Some(Res::StandardModule("edition prelude")),
        ("core prelude", "rust_2024") => Some(Res::StandardModule("core edition prelude")),
        ("boxed" | "edition prelude", "Box") => Some(Res::StandardPointer(StandardPointer::Box)),
        ("rc", "Rc") => Some(Res::StandardPointer(StandardPointer::Rc)),
        ("sync", "Arc") => Some(Res::StandardPointer(StandardPointer::Arc)),
        (module, name) => standard_trait(module, name).map(Res::StandardTrait),
    }
}

fn standard_binding(module: &str, name: &str) -> Option<Cand> {
    let normalized = facts::name_key(name);
    let name = normalized.as_ref();
    if !prelude_exports(module, name) {
        return None;
    }
    let module = prelude_base(module);
    if let Some(res) = standard_member(module, name) {
        return Some(Cand::of(res, TYPE));
    }
    let (res, ns) = match (module, name) {
        ("edition prelude", "String" | "Vec") => (Res::Extern(ExternTrail::default()), TYPE),
        ("edition prelude" | "core edition prelude", "Some" | "None" | "Ok" | "Err") => (Res::StandardVariant, TYPE | VALUE),
        ("edition prelude" | "core edition prelude", "drop" | "align_of" | "align_of_val" | "size_of" | "size_of_val") => {
            (Res::Extern(ExternTrail::default()), VALUE)
        }
        ("edition prelude" | "core edition prelude", "Option" | "Result" | "Copy" | "Send" | "Sized" | "Sync" | "Unpin"
            | "Drop" | "Fn" | "FnMut" | "FnOnce" | "AsyncFn" | "AsyncFnMut" | "AsyncFnOnce" | "Eq"
            | "FromIterator") => (Res::Extern(ExternTrail::default()), TYPE),
        _ => return None,
    };
    Some(Cand::of(res, ns))
}

/// Most standard modules are only partly modeled. An unlisted export can
/// still exist, but a prelude has its own bounded set of type and value names.
fn standard_glob_may_export(module: &str, name: &str) -> bool {
    !matches!(prelude_base(module), "std prelude" | "core prelude" | "edition prelude" | "core edition prelude")
        && !matches!(name, "Box" | "Rc" | "Arc")
}

fn extend_in(found: &mut Vec<Cand>, candidates: impl IntoIterator<Item = Cand>, namespaces: u8) {
    found.extend(candidates.into_iter().filter_map(|mut candidate| {
        candidate.ns &= namespaces;
        (candidate.ns != 0).then_some(candidate)
    }));
}

fn inherit_path(candidates: &mut [Cand], parent: &Cand) {
    for cand in candidates {
        let mut route = parent.route.clone();
        route.append(&mut cand.route);
        cand.route = route;
        cand.cfg |= parent.cfg;
    }
}

/// Per-lookup context: the overlay and the memo that keeps glob webs from
/// being walked again for every path segment.
#[derive(Default)]
pub(super) struct Cx<'a> {
    /// The use site's own facts, which replace its file's `use` items: a
    /// current file traced through a base package keeps its own imports.
    pub overlay: Option<(usize, &'a facts::FileFacts)>,
    /// The use site's facts, for types written at the site.
    pub site: Option<&'a facts::FileFacts>,
    /// The resolver-wide memo, usable when no overlay changes any answer.
    shared: Option<&'a Mutex<Memo>>,
    local: RefCell<Memo>,
    /// Answers a cycle cut short, valid until the outermost lookup returns.
    partial: RefCell<Memo>,
    /// The lookups in progress, each with whether a cycle back to an outer
    /// one cut its answer short (so it is not memoized).
    active: RefCell<Vec<(MemoKey, bool)>>,
    /// The endpoints of block imports are independent of the exported name
    /// being queried. Revisit a cut-short answer on the next outer lookup.
    block_paths: RefCell<HashMap<BlockPath, Vec<Cand>>>,
    partial_block_paths: RefCell<HashMap<BlockPath, Vec<Cand>>>,
    active_block_paths: RefCell<Vec<(BlockPath, bool)>>,
}

impl<'a> Cx<'a> {
    pub(super) fn new(overlay: Option<(usize, &'a facts::FileFacts)>, shared: Option<&'a Mutex<Memo>>) -> Self {
        Self { overlay, shared, ..Self::default() }
    }

    fn cached(&self, key: &MemoKey) -> Option<Vec<Cand>> {
        if let Some(found) = self.local.borrow().get(key).or(self.partial.borrow().get(key)) {
            return Some(found.clone());
        }
        self.shared.and_then(|shared| shared.lock().ok()?.get(key).cloned())
    }

    fn store(&self, key: MemoKey, found: &[Cand]) {
        match self.shared.and_then(|shared| shared.lock().ok()) {
            Some(mut shared) => {
                shared.insert(key, found.to_vec());
            }
            None => {
                self.local.borrow_mut().insert(key, found.to_vec());
            }
        }
    }
}

/// The lexical position of a written path, including block and type
/// parameter bindings.
pub(super) struct SiteScope<'a> {
    pub facts: &'a facts::FileFacts,
    pub byte: u32,
}

impl RustResolver {
    fn decls(&self, module: usize) -> &ModFacts {
        let node = &self.graph.mods[module];
        &self.facts[node.file].modules[node.local]
    }

    /// The module-level `use` items of `module`. Under an overlay of its
    /// file, they are those of the overlay's module on the same authored
    /// [route](facts::FileFacts::inline_route), and none when it has none.
    pub(super) fn uses<'s>(&'s self, cx: &Cx<'s>, module: usize) -> Vec<&'s UseEntry> {
        let node = &self.graph.mods[module];
        let own = &self.facts[node.file].modules[node.local];
        let source = match cx.overlay {
            Some((file, overlay)) if file == node.file => {
                overlay.module_by_route(&self.facts[file].inline_route(node.local)).map(|local| &overlay.modules[local])
            }
            _ => Some(own),
        };
        source.map(|module| module.uses.iter().filter(|entry| entry.block.is_none()).collect()).unwrap_or_default()
    }

    fn visible(&self, vis: &Vis, owner: usize, from: usize) -> bool {
        if from == FOREIGN {
            return *vis == Vis::Pub;
        }
        let graph = &self.graph;
        let same_crate = graph.mods[owner].krate == graph.mods[from].krate;
        match vis {
            Vis::Pub => true,
            Vis::Crate => same_crate,
            Vis::Module => same_crate && graph.is_ancestor_or_self(owner, from),
            Vis::Super => {
                same_crate && graph.mods[owner].parent.is_none_or(|parent| graph.is_ancestor_or_self(parent, from))
            }
            Vis::In(path) => {
                if !same_crate {
                    return false;
                }
                let mut module = if graph.edition_of(owner) == RustEdition::Rust2015
                    && !matches!(path.first().map(String::as_str), Some("self" | "super"))
                {
                    graph.root_of(owner)
                } else {
                    owner
                };
                for (at, segment) in path.iter().enumerate() {
                    module = match (at, segment.as_str()) {
                        (0, "crate") => graph.root_of(owner),
                        (0, "") if graph.edition_of(owner) == RustEdition::Rust2015 => graph.root_of(owner),
                        (_, "super") => match graph.mods[module].parent {
                            Some(parent) => parent,
                            None => return true,
                        },
                        (0, "self") => owner,
                        (_, name) => match graph.mods[module].children.get(name).map(Vec::as_slice) {
                            Some([(super::crates::Child::Mod(child), _, _)]) => *child,
                            _ => return true,
                        },
                    };
                }
                graph.is_ancestor_or_self(module, from)
            }
        }
    }

    /// What `name` binds to in `module` as seen from `from`: declarations,
    /// `mod` items and named imports, then globs where no explicit binding
    /// shares their namespace.
    ///
    /// A lookup that reaches itself again through globs or imports
    /// contributes nothing on the inner visit, so cycles terminate.
    pub(super) fn bindings(&self, cx: &Cx<'_>, module: usize, name: &str, from: usize, depth: usize) -> Vec<Cand> {
        let normalized = facts::name_key(name);
        let name = normalized.as_ref();
        let key = (module, name.to_string(), from);
        if let Some(found) = cx.cached(&key) {
            return found;
        }
        {
            let mut active = cx.active.borrow_mut();
            if let Some(at) = active.iter().position(|(known, _)| *known == key) {
                for frame in &mut active[at + 1..] {
                    frame.1 = true;
                }
                return Vec::new();
            }
            active.push((key.clone(), false));
        }
        let found = self.compute_bindings(cx, module, name, from, depth);
        let mut active = cx.active.borrow_mut();
        let cut_short = active.pop().is_some_and(|(_, cut_short)| cut_short);
        if !cut_short {
            cx.store(key, &found);
        } else if !active.is_empty() {
            cx.partial.borrow_mut().insert(key, found.clone());
        }
        if active.is_empty() {
            cx.partial.borrow_mut().clear();
        }
        found
    }

    fn compute_bindings(&self, cx: &Cx<'_>, module: usize, name: &str, from: usize, depth: usize) -> Vec<Cand> {
        if depth > MAX_DEPTH {
            return vec![Cand::limit(ResolutionLimit::UnsupportedForm)];
        }
        let node = &self.graph.mods[module];
        let decls = self.decls(module);
        let mut explicit: Vec<Cand> = Vec::new();
        for (index, item) in decls.items.iter().enumerate() {
            if item.name != name || !self.visible(&item.vis, module, from) {
                continue;
            }
            let res = item.extern_name.as_deref().map(|name| self.extern_crate(module, name))
                .unwrap_or(Res::Item { file: node.file, local: node.local, index, module });
            explicit.push(Cand { res, ns: item.ns, route: Vec::new(), cfg: item.cfg });
        }
        if node.parent.is_none() && from != FOREIGN && self.graph.mods[from].krate == node.krate
            && self.graph.edition_of(module) == RustEdition::Rust2015 && definitely_bound(&explicit) & TYPE == 0
            && name == if self.has_std(module) { "std" } else { "core" }
            && let Some(root) = facts::standard_root(name)
        {
            // Rust 2015 injects this extern crate at the crate root, even
            // when the source opts out of the implicit lexical preludes.
            explicit.push(Cand::of(Res::StandardModule(root), TYPE));
        }
        for (child, cfg, vis) in node.children.get(name).into_iter().flatten() {
            if !self.visible(vis, module, from) {
                continue;
            }
            let res = match child {
                super::crates::Child::Mod(child) => Res::Module(*child),
                super::crates::Child::Limit(limit) => Res::Limit(*limit),
            };
            explicit.push(Cand { res, ns: TYPE, route: Vec::new(), cfg: *cfg });
        }
        let uses = self.uses(cx, module);
        let file_path = &self.paths[node.file];
        for entry in uses.iter().filter(|entry| matches!(&entry.kind, UseKind::Named { name: bound } if bound == name)) {
            if !self.visible(&entry.vis, module, from) {
                continue;
            }
            let kind = if module == from { RouteKind::Import } else { RouteKind::Reexport };
            let step = RouteStep { kind, path: file_path.clone(), span: entry.span.clone() };
            for mut cand in self.import_endpoint(cx, module, entry, None, depth + 1) {
                cand.route.insert(0, step.clone());
                cand.cfg |= entry.cfg;
                explicit.push(cand);
            }
        }
        let shadowed = definitely_bound(&explicit);
        let mut globbed: Vec<Cand> = Vec::new();
        for entry in uses.iter().filter(|entry| entry.kind == UseKind::Glob) {
            if !self.visible(&entry.vis, module, from) {
                continue;
            }
            let step = RouteStep { kind: RouteKind::Glob, path: file_path.clone(), span: entry.span.clone() };
            let opened = self.import_endpoint(cx, module, entry, None, depth + 1);
            for mut cand in self.glob_bindings(cx, module, &opened, name, depth) {
                cand.ns &= !shadowed;
                if cand.ns == 0 {
                    continue;
                }
                cand.route.insert(0, step.clone());
                cand.cfg |= entry.cfg;
                globbed.push(cand);
            }
        }
        explicit.extend(globbed);
        explicit
    }

    /// What `name` binds to through a glob that opens `opened`.
    fn glob_bindings(&self, cx: &Cx<'_>, module: usize, opened: &[Cand], name: &str, depth: usize) -> Vec<Cand> {
        let opened = match Self::binding(opened) {
            Ok(Some(opened)) => opened,
            Ok(None) => return Vec::new(),
            Err(limit) => return vec![Cand::limit(limit)],
        };
        let mut found = match opened.res {
            Res::Module(opened) => self.bindings(cx, opened, name, module, depth + 1),
            Res::Item { file, local, index, module: owner } if self.item(file, local, index).kind == ItemKind::Enum => self
                .item(file, local, index)
                .members
                .iter()
                .enumerate()
                .filter(|(_, variant)| variant.name == name)
                .map(|(variant, member)| Cand {
                    res: Res::Variant { file, local, index, variant, module: owner },
                    ns: TYPE | VALUE,
                    route: Vec::new(),
                    cfg: member.cfg,
                })
                .collect(),
            Res::StandardModule(path) => standard_binding(path, name)
                .or_else(|| standard_glob_may_export(path, name).then(|| Cand::of(Res::OpaqueGlob, ANY)))
                .into_iter().collect(),
            Res::Extern(_) | Res::OpaqueGlob => vec![Cand::of(Res::OpaqueGlob, ANY)],
            Res::Unbound => Vec::new(),
            _ => vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
        };
        inherit_path(&mut found, opened);
        found
    }

    /// Resolve an import's path at its own declaration. Qualifiers can
    /// come from sibling globs, including ones that reach back to this import.
    fn block_path(&self, cx: &Cx<'_>, module: usize, entry: &UseEntry, facts: &facts::FileFacts, depth: usize) -> Vec<Cand> {
        let key = (module, entry.span.start_byte);
        if let Some(found) = cx.block_paths.borrow().get(&key).or(cx.partial_block_paths.borrow().get(&key)) {
            return found.clone();
        }
        {
            let mut active = cx.active_block_paths.borrow_mut();
            if let Some(at) = active.iter().position(|(known, _)| *known == key) {
                for frame in &mut active[at + 1..] {
                    frame.1 = true;
                }
                return Vec::new();
            }
            active.push((key, false));
        }
        let site = SiteScope { facts, byte: entry.span.start_byte };
        let mut found = self.import_endpoint(cx, module, entry, Some(&site), depth + 1);
        let mut active = cx.active_block_paths.borrow_mut();
        let cut_short = active.pop().is_some_and(|(_, cut_short)| cut_short);
        if cut_short {
            found.retain(|candidate| !matches!(candidate.res, Res::Extern(_) | Res::OpaqueGlob));
        }
        if !cut_short {
            cx.block_paths.borrow_mut().insert(key, found.clone());
        } else if !active.is_empty() {
            cx.partial_block_paths.borrow_mut().insert(key, found.clone());
        }
        if active.is_empty() {
            cx.partial_block_paths.borrow_mut().clear();
        }
        found
    }

    pub(super) fn import_endpoint(&self, cx: &Cx<'_>, module: usize, entry: &UseEntry, site: Option<&SiteScope<'_>>, depth: usize) -> Vec<Cand> {
        let ns = if entry.kind == UseKind::Glob { TYPE } else { ANY };
        let legacy = self.graph.edition_of(module) == RustEdition::Rust2015;
        let mut found = if legacy && !matches!(entry.path.first().map(String::as_str), Some("" | "crate" | "self" | "super" | "$crate")) {
            let rooted: Vec<_> = std::iter::once(String::new()).chain(entry.path.iter().cloned()).collect();
            self.resolve_path(cx, module, &rooted, ns, site, depth)
        } else {
            self.resolve_path(cx, module, &entry.path, ns, site, depth)
        };
        let authored_miss = found.iter().any(|candidate| candidate.res == Res::Unbound);
        found.retain(|candidate| candidate.res != Res::Unbound);
        // A bare `use dep;` can name an extern-prelude root while expanding
        // its own binding. A recursive multi-segment alias cannot invent one.
        if !legacy && found.is_empty() && let [name] = entry.path.as_slice()
            && (!authored_miss || matches!(&entry.kind, UseKind::Named { name: bound } if bound == name))
            && facts::is_identifier(name) && self.graph.mods[module].implicit_prelude
        {
            let roots = self.external_roots(module, name);
            if roots.is_empty() {
                return vec![Cand::of(Res::Extern(ExternTrail::root(name)), TYPE)];
            }
            return roots;
        }
        found
    }

    fn block_import(&self, cx: &Cx<'_>, module: usize, entry: &UseEntry, name: &str, facts: &facts::FileFacts, depth: usize) -> Vec<Cand> {
        let opened = self.block_path(cx, module, entry, facts, depth);
        let (kind, mut found) = match entry.kind {
            UseKind::Named { .. } => (RouteKind::Import, opened),
            UseKind::Glob => (RouteKind::Glob, self.glob_bindings(cx, module, &opened, name, depth)),
            UseKind::Anonymous => return Vec::new(),
        };
        if !found.is_empty() {
            let step = RouteStep { kind, path: self.paths[self.graph.mods[module].file].clone(), span: entry.span.clone() };
            for cand in &mut found {
                cand.route.insert(0, step.clone());
                cand.cfg |= entry.cfg;
            }
        }
        found
    }

    /// A known outside trait may supply a method even when its blanket
    /// impl lives outside the package.
    pub(super) fn outside_member_fallback(
        &self, cx: &Cx<'_>, site: (usize, Option<u32>), name: &str, known_trait: Option<&'static str>,
    ) -> bool {
        let (module, byte) = site;
        known_trait.is_some_and(|tr| self.trait_visibility(cx, module, byte, &Res::StandardTrait(tr)).is_some())
            || byte.is_some_and(|byte| self.method_import_may_supply(cx, module, byte, name))
    }

    /// Follow package glob re-exports for imports with unknown method
    /// competition or a recognized dot method surface.
    fn method_import_may_supply(
        &self, cx: &Cx<'_>, module: usize, byte: u32, name: &str,
    ) -> bool {
        let mut visited = HashSet::from([module]);
        let mut pending: Vec<_> = self.uses(cx, module).into_iter().map(|entry| (module, entry)).collect();
        if let Some(facts) = cx.site {
            let at = &facts.modules[facts.module_at(byte)];
            pending.extend(at.uses.iter().filter(|entry| {
                entry.block.is_some_and(|(start, end)| start <= byte && byte < end)
            }).map(|entry| (module, entry)));
        }
        while let Some((owner, entry)) = pending.pop() {
            let glob = entry.kind == UseKind::Glob;
            let endpoints = match (cx.site, entry.block) {
                (Some(facts), Some(_)) => self.block_path(cx, owner, entry, facts, 0),
                _ => self.import_endpoint(cx, owner, entry, None, 0),
            };
            for endpoint in endpoints {
                match endpoint.res {
                    Res::Extern(_) | Res::OpaqueGlob | Res::Limit(_) if endpoint.ns & TYPE != 0 => return true,
                    Res::StandardTrait(trait_name)
                        if standard_trait_method(trait_name, name).is_none_or(|method| method.is_some()) => return true,
                    Res::StandardModule("iter" | "future" | "ops" | "clone" | "convert" | "cmp" | "fmt" | "borrow" | "string") if glob => return true,
                    Res::Module(opened) if glob && visited.insert(opened) => {
                        pending.extend(self.uses(cx, opened).into_iter().filter(|entry| self.visible(&entry.vis, opened, module))
                            .map(|entry| (opened, entry)));
                    }
                    _ => {}
                }
            }
        }
        false
    }

    /// Whether this exact trait is in scope, with its conditional status.
    /// Compare the identity supplied by each enclosing scope. An inner
    /// lexical name can hide an outer trait in a written path while its
    /// methods remain available through the receiver.
    pub(super) fn trait_visibility(&self, cx: &Cx<'_>, module: usize, byte: Option<u32>, tr: &Res) -> Option<bool> {
        let name = match *tr {
            Res::Item { file, local, index, .. } if self.item(file, local, index).kind == ItemKind::Trait => {
                self.item(file, local, index).name.as_str()
            }
            Res::StandardTrait(name) => name,
            _ => return None,
        };
        let site = cx.site.zip(byte).map(|(facts, byte)| SiteScope { facts, byte });
        let matches = |items: &[Cand]| {
            Self::binding(items).ok().flatten().filter(|candidate| candidate.res == *tr).map(|candidate| candidate.cfg)
        };
        let named = |name| self.scope_lookup(cx, module, name, ScopeLookup::Traits, site.as_ref(), 0)
            .into_iter().filter(|candidate| candidate.res == *tr).map(|candidate| candidate.cfg).min();
        let mut conditional = match named(name) {
            Some(false) => return Some(false),
            Some(true) => true,
            None => false,
        };
        let mut visited = HashSet::from([(module, false)]);
        let mut pending: Vec<_> = self.uses(cx, module).into_iter().map(|entry| (module, entry, false)).collect();
        if let Some(site) = &site {
            let at = &site.facts.modules[site.facts.module_at(site.byte)];
            if let Some(found) = at.impls.iter().filter(|block| block.start <= site.byte && site.byte < block.end)
                .min_by_key(|block| block.end - block.start)
                .and_then(|block| {
                    let path = block.trait_path.as_ref()?;
                    let header = SiteScope { facts: site.facts, byte: block.start };
                    matches(&self.resolve_path(cx, module, path, TYPE, Some(&header), 0))
                })
            {
                if !found {
                    return Some(false);
                }
                conditional = true;
            }
            pending.extend(at.uses.iter().filter(|entry| {
                entry.block.is_some_and(|(start, end)| start <= site.byte && site.byte < end)
            }).map(|entry| (module, entry, false)));
        }
        while let Some((owner, entry, gate)) = pending.pop() {
            if let UseKind::Named { name: bound } = &entry.kind {
                // For forwarded aliases, the actual visible name and all
                // transitively gated hops are checked by scope lookup.
                if bound != name && let Some(found) = named(bound) {
                    if !found {
                        return Some(false);
                    }
                    conditional = true;
                }
                continue;
            }
            let endpoints = match (cx.site, entry.block) {
                (Some(facts), Some(_)) => self.block_path(cx, owner, entry, facts, 0),
                _ => self.import_endpoint(cx, owner, entry, None, 0),
            };
            if let Ok(Some(endpoint)) = Self::binding(&endpoints) {
                let gate = gate || entry.cfg || endpoint.cfg;
                match (&entry.kind, &endpoint.res) {
                    (UseKind::Anonymous, res) if res == tr => {
                        if !gate {
                            return Some(false);
                        }
                        conditional = true;
                    }
                    (UseKind::Glob, Res::Module(opened)) if visited.insert((*opened, gate)) => {
                        pending.extend(self.uses(cx, *opened).into_iter().filter(|entry| self.visible(&entry.vis, *opened, module))
                            .map(|entry| (*opened, entry, gate)));
                    }
                    _ => {}
                }
            }
        }
        conditional.then_some(true)
    }

    fn impl_member_access<'m>(
        &self,
        cx: &Cx<'_>,
        caller: (usize, Option<u32>),
        owner: usize,
        arguments: &[Argument],
        member: &'m ImplMember,
    ) -> Result<Option<(bool, &'m ImplSite)>, ResolutionLimit> {
        let (module, byte) = caller;
        let caller_crate = self.graph.mods[module].krate;
        let owner_crate = self.graph.mods[owner].krate;
        let mut conditional = None;
        let mut opaque = false;
        let mut unresolved = false;
        for site in member.placement.sites.iter().filter(|site| site.type_module == owner) {
            let applicability = site.arguments.applicability(arguments);
            if applicability == Applicability::Disjoint {
                continue;
            }
            let impl_crate = self.graph.mods[site.module].krate;
            let gate = if !member.placement.is_trait {
                if impl_crate == owner_crate && self.visible(&member.vis, site.module, module) {
                    Some(false)
                } else {
                    None
                }
            } else if impl_crate == owner_crate || impl_crate == caller_crate {
                match &site.tr {
                    Some(tr) if matches!(tr.res, Res::Item { .. } | Res::StandardTrait(_)) => {
                        self.trait_visibility(cx, module, byte, &tr.res).map(|gate| gate || tr.cfg)
                    }
                    _ => {
                        opaque = true;
                        None
                    }
                }
            } else {
                None
            };
            if let Some(gate) = gate {
                let module_gate = self.graph.mods[site.module].gated_by
                    .is_some_and(|ancestor| !self.graph.is_ancestor_or_self(ancestor, module));
                let lexical_gate = [member.placement.gate, member.gate].into_iter().flatten().any(|(start, end)| {
                    // The pinned span only describes the original bytes.
                    site.module != module || cx.overlay.is_some() || byte.is_none_or(|byte| !(start..end).contains(&byte))
                });
                if applicability == Applicability::Unknown {
                    unresolved = true;
                } else if gate || module_gate || lexical_gate {
                    conditional = Some((true, site));
                } else {
                    return Ok(Some((false, site)));
                }
            }
        }
        if unresolved {
            return Err(ResolutionLimit::MultipleMemberCandidates);
        }
        if opaque {
            return Err(ResolutionLimit::OutsideScope);
        }
        Ok(conditional)
    }

    /// A scoped trait can supply an omitted default or a member through
    /// an impl whose receiver type could not be placed.
    pub(super) fn inherited_member(
        &self,
        cx: &Cx<'_>,
        site: (usize, Option<u32>),
        receiver: (&Res, &[Argument]),
        name: &str,
        lookup: super::MemberLookup<'_>,
        eligible: impl Fn(Option<&facts::MethodReceiver>, bool) -> bool,
    ) -> bool {
        let (module, byte) = site;
        let (owner, arguments) = receiver;
        let owner_module = match owner {
            Res::Item { module, .. } => Some(*module),
            _ => None,
        };
        let placed = self.key(owner).and_then(|key| self.inherited_methods.get(&key));
        let unplaced = self.impl_crates(module, owner).filter_map(|krate| self.unplaced_trait_members.get(&krate));
        placed.into_iter().chain(unplaced).flatten().any(|member| {
            let unplaced = member.type_module.is_none();
            (unplaced || member.type_module == owner_module)
                && member.arguments.as_ref().is_none_or(|required| required.applicability(arguments) != Applicability::Disjoint)
                && (!unplaced || {
                    let same_impl_signature = lookup.selected().is_some_and(|selected| *selected.tr == member.tr)
                        && (member.indirect || matches!(member.tr, Res::Item { file, local, index, .. }
                            if self.item(file, local, index).parameters.is_empty()));
                    lookup.allows_unplaced(member.indirect, same_impl_signature)
                })
                && member.name == name && eligible(member.receiver.as_ref(), unplaced) &&
                self.trait_visibility(cx, module, byte, &member.tr).is_some()
        })
    }

    /// Read the first path segment from the closest applicable scope.
    /// Trait method search admits traits from every enclosing scope.
    fn scope_lookup(
        &self,
        cx: &Cx<'_>,
        module: usize,
        name: &str,
        mode: ScopeLookup,
        site: Option<&SiteScope<'_>>,
        depth: usize,
    ) -> Vec<Cand> {
        if depth > MAX_DEPTH {
            return vec![Cand::limit(ResolutionLimit::UnsupportedForm)];
        }
        let (ns, search_traits) = match mode {
            ScopeLookup::Namespace(ns) => (ns, false),
            ScopeLookup::Traits => (TYPE, true),
        };
        let normalized = facts::name_key(name);
        let name = normalized.as_ref();
        let mut found = Vec::new();
        let mut remaining = ns;
        let mut unresolved_named_import = false;
        if let Some(site) = site {
            let expanding = !cx.active_block_paths.borrow().is_empty();
            let byte = site.byte;
            let local = site.facts.module_at(byte);
            let declared = &site.facts.modules[local];
            let inside = |(start, end)| declared.span.0 <= start && start <= byte && byte < end;
            let mut scopes: BTreeMap<u32, (Vec<Cand>, Vec<&UseEntry>)> = BTreeMap::new();
            for item in site.facts.block_items.iter().filter(|item| item.name == name && inside(item.scope)) {
                scopes.entry(item.scope.0).or_default().0.push(Cand {
                    res: Res::Limit(ResolutionLimit::UnmodeledScopeRule), ns: item.ns, cfg: item.cfg, route: Vec::new(),
                });
            }
            for entry in &declared.uses {
                if let Some(block) = entry.block.filter(|block| inside(*block))
                    && (entry.kind == UseKind::Glob || matches!(&entry.kind, UseKind::Named { name: bound } if bound == name))
                {
                    scopes.entry(block.0).or_default().1.push(entry);
                }
            }
            let generic = if search_traits { None } else { site.facts.type_parameter_start(byte, name) };
            for (start, (items, imports)) in scopes.into_iter().rev() {
                let eligible = if generic.is_some_and(|scope| start < scope) { remaining & !TYPE } else { remaining };
                if eligible == 0 {
                    break;
                }
                let before = found.len();
                extend_in(&mut found, items, eligible);
                for entry in imports.iter().copied().filter(|entry| matches!(entry.kind, UseKind::Named { .. })) {
                    let path = self.block_import(cx, module, entry, name, site.facts, depth);
                    unresolved_named_import |= path.is_empty();
                    extend_in(&mut found, path, eligible);
                }
                let explicit = definitely_bound(&found[before..]);
                if eligible & !explicit != 0 {
                    for entry in imports.into_iter().filter(|entry| entry.kind == UseKind::Glob) {
                        extend_in(&mut found, self.block_import(cx, module, entry, name, site.facts, depth), eligible & !explicit);
                    }
                }
                // During import resolution a glob cannot silently hide a
                // different binding of its path head in an outer scope.
                let shadowed = if expanding { explicit } else { definitely_bound(&found[before..]) };
                if !search_traits {
                    remaining &= !shadowed;
                }
                if remaining == 0 {
                    return found;
                }
            }
            if generic.is_some() && remaining & TYPE != 0 {
                found.push(Cand::of(Res::Limit(ResolutionLimit::UnsupportedForm), TYPE));
                remaining &= !TYPE;
            }
        }
        if remaining != 0 {
            extend_in(&mut found, self.bindings(cx, module, name, module, depth), remaining);
        }
        let expanding_this_name = cx.active.borrow().iter().any(|((owner, known, from), _)| {
            *owner == module && known == name && *from == module
        });
        if !expanding_this_name {
            let unbound = if search_traits { TYPE } else { remaining & !definitely_bound(&found) };
            if unbound != 0 {
                extend_in(&mut found, self.implicit_bindings(module, name, unbound), unbound);
            }
            if found.is_empty() && !matches!(name, "std" | "core" | "alloc") && self.decls(module).has_item_macro {
                return vec![Cand::limit(ResolutionLimit::UnsupportedForm)];
            }
        }
        // A failed named package route or its recursive expansion cannot
        // turn that spelling into a new guessed external path head.
        if found.is_empty() && (expanding_this_name || unresolved_named_import
            || self.uses(cx, module).iter().any(|entry| matches!(&entry.kind, UseKind::Named { name: bound } if bound == name)))
        {
            found.push(Cand::of(Res::Unbound, ns));
        }
        found
    }

    fn implicit_bindings(&self, module: usize, name: &str, ns: u8) -> Vec<Cand> {
        if !self.graph.mods[module].implicit_prelude {
            return Vec::new();
        }
        let mut found = if ns & TYPE != 0 { self.external_roots(module, name) } else { Vec::new() };
        let prelude = edition_prelude(self.graph.edition_of(module), self.has_std(module));
        let unbound = ns & !definitely_bound(&found);
        extend_in(&mut found, standard_binding(prelude, name), unbound);
        found
    }

    pub(super) fn implicit_prelude_supplies_trait(&self, module: usize, name: &str) -> bool {
        self.graph.mods[module].implicit_prelude
            && standard_binding(edition_prelude(self.graph.edition_of(module), self.has_std(module)), name)
                .is_some_and(|candidate| matches!(candidate.res, Res::StandardTrait(_)))
    }

    pub(super) fn has_std(&self, module: usize) -> bool {
        let root_file = self.graph.mods[self.graph.root_of(module)].file;
        !self.facts[root_file].no_std
    }

    /// Crate-root `extern crate` names and the implicit external prelude.
    fn external_roots(&self, module: usize, name: &str) -> Vec<Cand> {
        let name = facts::name_key(name);
        let name = name.as_ref();
        let root = self.graph.root_of(module);
        let mut found: Vec<_> = self.decls(root).items.iter().filter_map(|item| {
            let original = item.extern_name.as_deref().filter(|_| item.name == name)?;
            Some(Cand { res: self.extern_crate(module, original), ns: TYPE, route: Vec::new(), cfg: item.cfg })
        }).collect();
        if definitely_bound(&found) == 0 {
            found.extend(self.library(module, name).or_else(|| match name {
                "std" if self.has_std(module) => Some(Cand::of(Res::StandardModule("std"), TYPE)),
                "core" => Some(Cand::of(Res::StandardModule("core"), TYPE)),
                _ => None,
            }));
        }
        found
    }

    fn extern_crate(&self, module: usize, original: &str) -> Res {
        match original {
            "self" => Res::Module(self.graph.root_of(module)),
            name => self.library(module, name).map(|candidate| candidate.res)
                .or_else(|| facts::standard_root(name).map(Res::StandardModule)).unwrap_or_else(|| Res::Extern(ExternTrail::root(name))),
        }
    }

    /// The package's library named `name` as an extern crate of the crate
    /// of `module`: a binary, test, example or bench crate sees it. A library
    /// whose root file is not captured proves nothing.
    fn library(&self, module: usize, name: &str) -> Option<Cand> {
        let krate = &self.graph.crates[self.graph.mods[module].krate];
        if !krate.sees_lib || self.graph.lib_name.as_deref() != Some(facts::name_key(name).as_ref()) {
            return None;
        }
        Some(match self.graph.lib {
            Some(root) => Cand::of(Res::Module(root), TYPE),
            None => Cand::limit(ResolutionLimit::ModuleNotInTree),
        })
    }

    /// Every binding of the path `segments` written in `module`, its last
    /// segment in the namespaces `ns`.
    pub(super) fn resolve_path(
        &self,
        cx: &Cx<'_>,
        module: usize,
        segments: &[String],
        ns: u8,
        site: Option<&SiteScope<'_>>,
        depth: usize,
    ) -> Vec<Cand> {
        let Some(first) = segments.first() else { return Vec::new() };
        let graph = &self.graph;
        let (mut current, mut next) = match first.as_str() {
            "" if graph.edition_of(module) == RustEdition::Rust2015 => {
                (vec![Cand::of(Res::Module(graph.root_of(module)), TYPE)], 1)
            }
            "" => {
                let Some(name) = segments.get(1) else { return Vec::new() };
                let mut found = self.external_roots(module, name);
                if found.is_empty() {
                    found.push(Cand::of(Res::Extern(ExternTrail::root(name)), TYPE));
                }
                (found, 2)
            }
            "crate" => (vec![Cand::of(Res::Module(graph.root_of(module)), TYPE)], 1),
            "self" => (vec![Cand::of(Res::Module(module), TYPE)], 1),
            "super" => {
                let mut at = module;
                let mut count = 0;
                while segments.get(count).is_some_and(|segment| segment == "super") {
                    match graph.mods[at].parent {
                        Some(parent) => at = parent,
                        None => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
                    }
                    count += 1;
                }
                (vec![Cand::of(Res::Module(at), TYPE)], count)
            }
            "Self" | "$crate" => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
            name if !facts::is_identifier(name) => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
            name => {
                // A qualified path needs a type head. A bare value path
                // can still name a function or tuple constructor.
                let head = if segments.len() > 1 { TYPE } else { ns };
                let mut found = self.scope_lookup(cx, module, name, ScopeLookup::Namespace(head), site, depth);
                if found.is_empty() && segments.len() > 1 && graph.mods[module].implicit_prelude {
                    found.push(Cand::of(Res::Extern(ExternTrail::root(name)), TYPE));
                }
                (found, 1)
            }
        };
        while let Some(segment) = segments.get(next) {
            current = self.step(cx, module, current, segment, site.map(|site| site.byte), depth);
            next += 1;
        }
        current.retain_mut(|cand| {
            cand.ns &= ns;
            cand.ns != 0
        });
        current
    }

    /// The bindings of `segment` inside the single module or type `current`
    /// names, as seen from `from`.
    pub(super) fn step(&self, cx: &Cx<'_>, from: usize, current: Vec<Cand>, segment: &str, byte: Option<u32>, depth: usize) -> Vec<Cand> {
        self.instantiated_step(cx, (from, byte), current, segment, &[], depth)
    }

    pub(super) fn instantiated_step(
        &self, cx: &Cx<'_>, site: (usize, Option<u32>), mut current: Vec<Cand>, segment: &str,
        arguments: &[Argument], depth: usize,
    ) -> Vec<Cand> {
        let (from, _) = site;
        current.retain(|cand| cand.ns & TYPE != 0);
        let owner = match Self::binding(&current) {
            Ok(Some(owner)) => owner,
            Ok(None) => return Vec::new(),
            Err(limit) => return vec![Cand::limit(limit)],
        };
        let mut found = match owner.res {
            Res::Module(module) => {
                let found = self.bindings(cx, module, segment, from, depth + 1);
                if found.is_empty() && self.decls(module).has_item_macro {
                    vec![Cand::limit(ResolutionLimit::UnsupportedForm)]
                } else {
                    found
                }
            }
            Res::Item { .. } => self.qualified_members(cx, site, (&owner.res, arguments), segment),
            Res::StandardModule(path) => vec![standard_binding(path, segment).unwrap_or_else(|| Cand::of(Res::Extern(ExternTrail::default()), ANY))],
            Res::StandardPointer(_) | Res::StandardTrait(_) | Res::StandardVariant => vec![Cand::limit(ResolutionLimit::OutsideScope)],
            Res::Unbound => Vec::new(),
            Res::Extern(ref trail) => vec![Cand::of(Res::Extern(trail.child(segment)), ANY)],
            _ => vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
        };
        inherit_path(&mut found, owner);
        found
    }

    /// Check visibility before a qualified member can win over fallback.
    /// A gated member may vanish in another configuration.
    pub(super) fn qualified_members(
        &self, cx: &Cx<'_>, site: (usize, Option<u32>), receiver: (&Res, &[Argument]), name: &str,
    ) -> Vec<Cand> {
        let (module, byte) = site;
        let (owner, _) = receiver;
        let mut found = self.member_candidates(receiver, name, Some((cx, module, byte)));
        if found.iter().any(|candidate| !candidate.cfg && matches!(candidate.res, Res::Assoc { inherent: true, .. })) {
            // A definite inherent item wins qualified lookup even when an
            // in-scope trait provides an item of the same name.
            found.retain(|candidate| !matches!(candidate.res, Res::Assoc { inherent: false, tr: Some(_), .. }));
        }
        if found.len() > 1 {
            return vec![Cand::limit(ResolutionLimit::MultipleMemberCandidates)];
        }
        let normalized = facts::name_key(name);
        let name = normalized.as_ref();
        let possible_trait = |selected| {
            let lookup = super::MemberLookup::Qualified { selected };
            self.inherited_member(cx, site, receiver, name, lookup, |_, _| true)
                || self.standard_trait_may_supply_method(cx, site, receiver, name, lookup, |receiver| {
                    matches!(receiver, super::StandardReceiver::Nominal(_))
                })
        };
        let unplaced = self.unplaced_members.get(name)
            .is_some_and(|members| members.iter().any(|member| !member.indirect));
        let outside = || self.outside_associated_fallback(cx, module, owner, name, byte);
        if let Some(candidate) = found.first().filter(|candidate| !candidate.cfg) {
            if let Res::Assoc { inherent: false, tr, file, name_start, .. } = &candidate.res
                && matches!(*owner, Res::Item { file, local, index, .. } if self.item(file, local, index).kind != ItemKind::Trait)
            {
                let selected = tr.as_deref().map(|tr| super::SelectedMember { tr, declaration: (*file, *name_start) });
                if possible_trait(selected) || unplaced {
                    return vec![Cand::limit(ResolutionLimit::MultipleMemberCandidates)];
                }
                if self.may_have_unmodeled_trait_impl(module, owner) {
                    return vec![Cand::limit(ResolutionLimit::AmbiguousModuleRoute)];
                }
                // A blanket conversion can share the selected trait's identity
                // while differing in its destination type.
                if outside() {
                    return vec![Cand::limit(ResolutionLimit::OutsideScope)];
                }
            }
            return found;
        }
        let limit = if possible_trait(None) || unplaced {
            ResolutionLimit::MultipleMemberCandidates
        } else if self.may_have_unmodeled_trait_impl(module, owner) {
            ResolutionLimit::AmbiguousModuleRoute
        } else if outside() {
            ResolutionLimit::OutsideScope
        } else {
            return found;
        };
        vec![Cand::limit(if found.is_empty() { limit } else { ResolutionLimit::ConditionalDeclaration })]
    }

    /// Trait defaults can come from an impl with no authored members. A
    /// cut placement in the caller's or receiver's crate can supply one.
    pub(super) fn may_have_unmodeled_trait_impl(&self, module: usize, owner: &Res) -> bool {
        self.impl_crates(module, owner).any(|krate| self.graph.unmodeled_trait_crates.contains(&krate))
    }

    fn outside_associated_fallback(&self, cx: &Cx<'_>, module: usize, owner: &Res, name: &str, byte: Option<u32>) -> bool {
        let trait_name = blanket_conversion_trait(name).or_else(|| {
            (name == "default" && self.derived_trait(owner, |name| name == "Default")).then_some("Default")
        });
        self.outside_member_fallback(cx, (module, byte), name, trait_name)
    }

    pub(super) fn type_fields(&self, owner: &Res, name: &str) -> Vec<Cand> {
        let found = self.member_candidates((owner, &[]), name, None);
        if found.len() > 1 {
            return vec![Cand::limit(ResolutionLimit::MultipleMemberCandidates)];
        }
        found
    }

    /// Fields use their declared owner directly. Associated lookup needs
    /// the call position to check access to the impl or its trait.
    pub(super) fn member_candidates(
        &self, receiver: (&Res, &[Argument]), name: &str, access: Option<(&Cx<'_>, usize, Option<u32>)>,
    ) -> Vec<Cand> {
        let (owner, arguments) = receiver;
        let normalized = facts::name_key(name);
        let name = normalized.as_ref();
        let mut found: Vec<Cand> = Vec::new();
        match *owner {
            Res::Item { file, local, index, module: owner_module } => {
                let item = self.item(file, local, index);
                match item.kind {
                    // A written alias may itself name an indirect owner.
                    ItemKind::TypeAlias => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
                    ItemKind::Struct | ItemKind::Union | ItemKind::Enum | ItemKind::Trait => {}
                    _ => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
                }
                for (at, member) in item.members.iter().enumerate().filter(|(_, member)| member.name == name) {
                    let res = match member.kind {
                        MemberKind::Variant => Res::Variant { file, local, index, variant: at, module: owner_module },
                        MemberKind::Field if access.is_none() => Res::Field { file, name_start: member.name_start },
                        MemberKind::Field => continue,
                        MemberKind::Assoc => {
                            Res::Assoc {
                                file, name_start: member.name_start, module: owner_module, return_type: member.type_text.clone(),
                                receiver: member.receiver.clone(), inherent: false, tr: None,
                            }
                        }
                    };
                    found.push(Cand { res, ns: ANY, route: Vec::new(), cfg: member.cfg });
                }
                if let Some((cx, module, byte)) = access {
                    for member in self.impls.get(&(file, item.name_start)).into_iter().flatten().filter(|member| member.name == name) {
                        let (conditional, placement) = match self.impl_member_access(cx, (module, byte), owner_module, arguments, member) {
                            Ok(Some(access)) => access,
                            Ok(None) => continue,
                            Err(limit) => {
                                found.push(Cand::limit(limit));
                                continue;
                            }
                        };
                        found.push(Cand {
                            res: Res::Assoc {
                                file: member.file, name_start: member.name_start, module: placement.module, return_type: member.return_type.clone(),
                                receiver: member.receiver.clone(), inherent: !member.placement.is_trait,
                                tr: placement.tr.as_ref().map(|candidate| Box::new(candidate.res.clone())),
                            },
                            ns: ANY,
                            route: Vec::new(),
                            cfg: conditional,
                        });
                    }
                }
            }
            Res::Variant { file, local, index, variant, .. } if access.is_none() => {
                let member = &self.item(file, local, index).members[variant];
                for field in member.fields.iter().filter(|field| field.name == name) {
                    found.push(Cand { res: Res::Field { file, name_start: field.name_start }, ns: ANY, route: Vec::new(), cfg: field.cfg });
                }
            }
            Res::Extern(_) => {}
            _ => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
        }
        found
    }

    /// An applicable or unresolved `Deref` route can supply members from
    /// another type even when the trait is outside the caller's scope.
    pub(super) fn derefs(&self, caller: usize, owner: &Res, arguments: &[Argument]) -> bool {
        let Res::Item { file, local, index, module } = *owner else { return true };
        let start = self.item(file, local, index).name_start;
        let key = (file, start);
        let is_deref = |name| matches!(name, "Deref" | "DerefMut");
        let known = self.standard_trait_impls.get(&(key, module))
            .is_some_and(|traits| traits.iter().any(|implementation| {
                is_deref(implementation.name) && implementation.arguments.applicability(arguments) != Applicability::Disjoint
            }));
        let unplaced = self.impl_crates(caller, owner)
            .filter_map(|krate| self.unplaced_standard_trait_impls.get(&krate)).flatten()
            .any(|&(name, _)| is_deref(name));
        known || unplaced || self.impls.get(&key)
            .is_some_and(|members| members.iter().any(|member| member.placement.is_trait
                && matches!(member.name.as_str(), "deref" | "deref_mut")
                && member.placement.sites.iter().any(|site| {
                    site.type_module == module
                        && site.arguments.applicability(arguments) != Applicability::Disjoint
                        && site.tr.as_ref().is_none_or(|candidate| {
                            !matches!(candidate.res, Res::Item { .. } | Res::StandardTrait(_))
                        })
                })))
            || self.unplaced_deref
    }
}

impl RustResolver {
    /// Every binding of `segments` written below this package's library by
    /// a crate of another package: each module step sees only `pub` items
    /// and `pub use` re-exports, and an associated item is kept only when
    /// a trait supplies it or its inherent declaration is `pub`.
    pub(super) fn exported_path(&self, segments: &[String]) -> Vec<Cand> {
        let Some(root) = self.graph.lib else { return vec![Cand::limit(ResolutionLimit::ModuleNotInTree)] };
        let cx = Cx::new(None, Some(&self.memo));
        let mut current = vec![Cand::of(Res::Module(root), TYPE)];
        for segment in segments {
            current.retain(|cand| cand.ns & TYPE != 0);
            let owner = match Self::binding(&current) {
                Ok(Some(owner)) => owner.clone(),
                Ok(None) => return Vec::new(),
                Err(limit) => return vec![Cand::limit(limit)],
            };
            current = match owner.res {
                Res::Module(module) => {
                    let mut found = self.bindings(&cx, module, segment, FOREIGN, 0);
                    if found.is_empty() && self.decls(module).has_item_macro {
                        found.push(Cand::limit(ResolutionLimit::UnsupportedForm));
                    }
                    inherit_path(&mut found, &owner);
                    found
                }
                Res::Item { module, .. } => self
                    .step(&cx, module, vec![owner.clone()], segment, None, 0)
                    .into_iter()
                    .filter_map(|cand| self.foreign_member(cand))
                    .collect(),
                _ => self.step(&cx, root, vec![owner.clone()], segment, None, 0),
            };
        }
        current
    }

    /// `cand` as another package sees it: `None` for a non-`pub` inherent
    /// member, a limit for one whose declaration is not indexed.
    fn foreign_member(&self, cand: Cand) -> Option<Cand> {
        let Res::Assoc { file, name_start, inherent: true, .. } = cand.res else { return Some(cand) };
        let member = self.impls.values().flatten().find(|member| member.file == file && member.name_start == name_start);
        match member {
            Some(member) if member.vis == Vis::Pub => Some(cand),
            Some(_) => None,
            None => Some(Cand::limit(ResolutionLimit::UnsupportedForm)),
        }
    }
}
