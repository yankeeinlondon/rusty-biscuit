//! Name and path lookup in the module trees: a module's own declarations
//! and named imports, then its globs (followed through other modules with a
//! visited set, so glob cycles terminate), with visibility checked at every
//! hop. Unqualified paths in a body start in the innermost block. A
//! definite binding shadows outer scopes and same-scope globs in its own
//! namespace. A gated binding leaves lower-priority candidates visible.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use super::facts::{self, ItemKind, MemberKind, ModFacts, UseEntry, UseKind, Vis, ANY, TYPE, VALUE};
use super::{Cand, Res, RustResolver};
use crate::package::references::resolver::{ResolutionLimit, RouteKind, RouteStep};

/// Hops a lookup may follow before it gives up.
const MAX_DEPTH: usize = 48;

/// Memoized [`RustResolver::bindings`] answers by `(module, name, from)`.
pub(super) type Memo = HashMap<(usize, String, usize), Vec<Cand>>;

type MemoKey = (usize, String, usize);
type BlockPath = (usize, u32);

fn definitely_bound(candidates: &[Cand]) -> u8 {
    candidates.iter().filter(|candidate| !candidate.cfg).fold(0, |namespaces, candidate| namespaces | candidate.ns)
}

fn extend_in(found: &mut Vec<Cand>, candidates: Vec<Cand>, namespaces: u8) {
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

    /// The module-level `use` items of `module`.
    pub(super) fn uses<'s>(&'s self, cx: &Cx<'s>, module: usize) -> Vec<&'s UseEntry> {
        let node = &self.graph.mods[module];
        let own = &self.facts[node.file].modules[node.local];
        let source = match cx.overlay {
            Some((file, overlay)) if file == node.file => overlay.module_by_inline(&own.inline),
            _ => Some(own),
        };
        source.map(|module| module.uses.iter().filter(|entry| entry.block.is_none()).collect()).unwrap_or_default()
    }

    fn visible(&self, vis: &Vis, owner: usize, from: usize) -> bool {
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
                let mut module = owner;
                for (at, segment) in path.iter().enumerate() {
                    module = match (at, segment.as_str()) {
                        (0, "crate") => graph.root_of(owner),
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
            let res = match item.kind {
                ItemKind::ExternCrate { self_crate: true } => Res::Module(self.graph.root_of(module)),
                ItemKind::ExternCrate { .. } => Res::Extern,
                _ => Res::Item { file: node.file, local: node.local, index, module },
            };
            explicit.push(Cand { res, ns: item.ns, route: Vec::new(), cfg: item.cfg });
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
            for mut cand in self.resolve_path(cx, module, &entry.path, ANY, None, depth + 1) {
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
            let opened = self.resolve_path(cx, module, &entry.path, TYPE, None, depth + 1);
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
        let opened = match self.binding(opened) {
            Ok(Some(opened)) => opened,
            Ok(None) => return Vec::new(),
            Err(limit) => return vec![Cand::limit(limit)],
        };
        let mut found = match opened.res {
            Res::Module(opened) => self.bindings(cx, opened, name, module, depth + 1),
            Res::Item { file, local, index, .. } if self.item(file, local, index).kind == ItemKind::Enum => self
                .item(file, local, index)
                .members
                .iter()
                .enumerate()
                .filter(|(_, variant)| variant.name == name)
                .map(|(variant, member)| Cand {
                    res: Res::Variant { file, local, index, variant },
                    ns: TYPE | VALUE,
                    route: Vec::new(),
                    cfg: member.cfg,
                })
                .collect(),
            Res::Extern => Vec::new(),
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
        let ns = if entry.kind == UseKind::Glob { TYPE } else { ANY };
        let found = self.resolve_path(cx, module, &entry.path, ns, Some(&site), depth + 1);
        let mut active = cx.active_block_paths.borrow_mut();
        let cut_short = active.pop().is_some_and(|(_, cut_short)| cut_short);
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

    fn block_import(&self, cx: &Cx<'_>, module: usize, entry: &UseEntry, name: &str, facts: &facts::FileFacts, depth: usize) -> Vec<Cand> {
        let opened = self.block_path(cx, module, entry, facts, depth);
        let (kind, mut found) = match entry.kind {
            UseKind::Named { .. } => (RouteKind::Import, opened),
            UseKind::Glob => (RouteKind::Glob, self.glob_bindings(cx, module, &opened, name, depth)),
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

    /// The first path segment, starting at the nearest block that binds it
    /// in the queried namespace and falling back to the module.
    fn scope_lookup(
        &self,
        cx: &Cx<'_>,
        module: usize,
        name: &str,
        ns: u8,
        site: Option<&SiteScope<'_>>,
        depth: usize,
    ) -> Vec<Cand> {
        if depth > MAX_DEPTH {
            return vec![Cand::limit(ResolutionLimit::UnsupportedForm)];
        }
        let normalized = facts::name_key(name);
        let name = normalized.as_ref();
        let mut found = Vec::new();
        let mut remaining = ns;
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
            let generic = site.facts.type_parameter_start(byte, name);
            for (start, (items, imports)) in scopes.into_iter().rev() {
                let eligible = if generic.is_some_and(|scope| start < scope) { remaining & !TYPE } else { remaining };
                if eligible == 0 {
                    break;
                }
                let before = found.len();
                extend_in(&mut found, items, eligible);
                for entry in imports.iter().copied().filter(|entry| matches!(entry.kind, UseKind::Named { .. })) {
                    extend_in(&mut found, self.block_import(cx, module, entry, name, site.facts, depth), eligible);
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
                remaining &= !shadowed;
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
        if !found.is_empty() {
            if remaining & TYPE != 0
                && definitely_bound(&found) & TYPE == 0
                && found.iter().any(|cand| cand.cfg && cand.ns & TYPE != 0)
                && let Some(fallback) = self.implicit_type(module, name)
            {
                found.push(fallback);
            }
            return found;
        }
        // The name's own lookup in this module is in progress (`use
        // a::{a}` resolving `a`): it is not an outside name.
        let key = (module, name.to_string(), module);
        if cx.active.borrow().iter().any(|(known, _)| *known == key) {
            return Vec::new();
        }
        if let Some(lib) = self.library(module, name) {
            return vec![lib];
        }
        if !matches!(name, "std" | "core" | "alloc") && self.decls(module).has_item_macro {
            return vec![Cand::limit(ResolutionLimit::UnsupportedForm)];
        }
        vec![Cand::of(Res::Extern, ANY)]
    }

    // Known prelude types can compete with a gated package name. Receiver
    // lookup already recognizes standard Box and qualified std paths.
    fn implicit_type(&self, module: usize, name: &str) -> Option<Cand> {
        if !self.graph.mods[module].implicit_prelude {
            return None;
        }
        self.library(module, name).or_else(|| {
            let root_file = self.graph.mods[self.graph.root_of(module)].file;
            (matches!(name, "Box" | "std") && !self.facts[root_file].no_std).then(|| Cand::of(Res::Extern, TYPE))
        })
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
            "" => {
                let Some(name) = segments.get(1) else { return Vec::new() };
                (vec![self.library(module, name).unwrap_or(Cand::of(Res::Extern, TYPE))], 2)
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
                (self.scope_lookup(cx, module, name, head, site, depth), 1)
            }
        };
        while let Some(segment) = segments.get(next) {
            current = self.step(cx, module, current, segment, depth);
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
    pub(super) fn step(&self, cx: &Cx<'_>, from: usize, mut current: Vec<Cand>, segment: &str, depth: usize) -> Vec<Cand> {
        current.retain(|cand| cand.ns & TYPE != 0);
        let owner = match self.binding(&current) {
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
            Res::Item { .. } => self.type_members(&owner.res, segment, false),
            Res::Extern => vec![Cand::of(Res::Extern, ANY)],
            _ => vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
        };
        inherit_path(&mut found, owner);
        found
    }

    /// The members named `name` of the type `owner` resolves to: variants,
    /// trait items and `impl` members (fields too, for `fields`).
    pub(super) fn type_members(&self, owner: &Res, name: &str, fields: bool) -> Vec<Cand> {
        let normalized = facts::name_key(name);
        let name = normalized.as_ref();
        let mut found: Vec<Cand> = Vec::new();
        match *owner {
            Res::Item { file, local, index, .. } => {
                let item = self.item(file, local, index);
                match item.kind {
                    ItemKind::TypeAlias => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
                    ItemKind::Struct | ItemKind::Union | ItemKind::Enum | ItemKind::Trait => {}
                    _ => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
                }
                for (at, member) in item.members.iter().enumerate().filter(|(_, member)| member.name == name) {
                    let res = match member.kind {
                        MemberKind::Variant => Res::Variant { file, local, index, variant: at },
                        MemberKind::Field if fields => Res::Field { file, name_start: member.name_start },
                        MemberKind::Field => continue,
                        MemberKind::Assoc => {
                            Res::Assoc { file, name_start: member.name_start, return_type: member.type_text.clone() }
                        }
                    };
                    found.push(Cand { res, ns: ANY, route: Vec::new(), cfg: member.cfg });
                }
                if !fields {
                    for member in self.impls.get(&(file, item.name_start)).into_iter().flatten().filter(|member| member.name == name) {
                        found.push(Cand {
                            res: Res::Assoc { file: member.file, name_start: member.name_start, return_type: member.return_type.clone() },
                            ns: ANY,
                            route: Vec::new(),
                            cfg: member.cfg,
                        });
                    }
                }
            }
            Res::Variant { file, local, index, variant } if fields => {
                let member = &self.item(file, local, index).members[variant];
                for field in member.fields.iter().filter(|field| field.name == name) {
                    found.push(Cand { res: Res::Field { file, name_start: field.name_start }, ns: ANY, route: Vec::new(), cfg: field.cfg });
                }
            }
            Res::Extern => {}
            _ => return vec![Cand::limit(ResolutionLimit::UnsupportedForm)],
        }
        if found.len() > 1 {
            return vec![Cand::limit(ResolutionLimit::MultipleMemberCandidates)];
        }
        if found.is_empty() && !fields && (self.trait_members.contains(name) || self.unplaced_members.contains(name)) {
            return vec![Cand::limit(ResolutionLimit::MultipleMemberCandidates)];
        }
        found
    }

    /// Whether the type `owner` has an `impl Deref`, through which a field
    /// of another type may be reached.
    pub(super) fn derefs(&self, owner: &Res) -> bool {
        let Res::Item { file, local, index, .. } = *owner else { return true };
        let start = self.item(file, local, index).name_start;
        self.impls
            .get(&(file, start))
            .is_some_and(|members| members.iter().any(|member| member.trait_name.as_deref().is_some_and(|name| name == "Deref" || name == "DerefMut")))
            || self.unplaced_members.contains("deref")
    }
}
