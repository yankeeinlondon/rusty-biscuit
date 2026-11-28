//! The Scala package resolver: packages from written package clauses, and
//! name, import, qualified-path, export and member lookups over them.
//!
//! A use sees, innermost first, its lexical bindings and enclosing template
//! members, the top-level definitions of its own file, its imports, and
//! the definitions other files place in its package. Nearer imports
//! shadow equally ranked imports. Named imports outrank wildcards in
//! their scope and hide wildcards farther out. Import and export
//! qualifiers use the scope at the clause, with a package and root lookup
//! when no lexical binding supplies the head.
//! Scala 3 `export` clauses forward object members only where the re-export
//! report reads them as definite. Members resolve only from a written class
//! type (an annotation or `new T`), and a method only when it is `final` or
//! its class is. User contract: `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rayon::prelude::*;
use tree_sitter::Node;

use facts::{Clause, Def, DefKind, Local, Syntax, bare, local_binding};

use super::resolver::{Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::shared::{Occurrence, ReexportEntry, SymbolScope, TextSpan};

use ResolutionLimit as Limit;

type Res<T> = Result<T, Limit>;

/// Forwarding hops followed before a route is declined as unsupported.
const MAX_DEPTH: usize = 16;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    let files: Vec<ScalaFile> = cx
        .files
        .par_iter()
        .map(|input| {
            let report = input.index.reexports.as_ref();
            ScalaFile {
                path: input.path.to_path_buf(),
                hash: input.source.hash().to_string(),
                syntax: facts::parse(input.source.source()).map(Arc::new),
                records: input
                    .index
                    .symbols
                    .iter()
                    .filter(|record| record.scope != SymbolScope::Local)
                    .filter_map(|record| Some((record.source.name_span.as_ref()?.start_byte, record.identity.qualified_name.clone())))
                    .collect(),
                exports: report.map(|report| report.entries.clone()).unwrap_or_default(),
                export_limits: report.map(|report| report.coverage.limits.iter().map(|limit| limit.span.clone()).collect()).unwrap_or_default(),
            }
        })
        .collect();
    let mut packages: HashMap<String, Vec<usize>> = HashMap::new();
    let mut prefixes: HashSet<String> = HashSet::new();
    for (at, file) in files.iter().enumerate() {
        let Some(syntax) = &file.syntax else { continue };
        let package = &syntax.facts.package;
        packages.entry(package.clone()).or_default().push(at);
        let mut prefix = String::new();
        for segment in package.split('.').filter(|segment| !segment.is_empty()) {
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(segment);
            prefixes.insert(prefix.clone());
        }
    }
    Box::new(ScalaResolver {
        by_path: files.iter().enumerate().map(|(at, file)| (file.path.clone(), at)).collect(),
        files,
        packages,
        prefixes,
        sites: Mutex::new(HashMap::new()),
    })
}

struct ScalaFile {
    path: PathBuf,
    hash: String,
    syntax: Option<Arc<Syntax>>,
    records: HashMap<u32, String>,
    exports: Vec<ReexportEntry>,
    /// Regions the re-export report could not read.
    export_limits: Vec<TextSpan>,
}

struct ScalaResolver {
    files: Vec<ScalaFile>,
    by_path: HashMap<PathBuf, usize>,
    /// Package path to the files declaring it.
    packages: HashMap<String, Vec<usize>>,
    /// Every package path and prefix of one (`a`, `a.b` for `a.b`).
    prefixes: HashSet<String>,
    sites: Mutex<HashMap<String, Option<Arc<Syntax>>>>,
}

/// A definition: its input file and its index path through nested
/// templates.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DefRef {
    file: usize,
    path: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Val {
    Package(String),
    /// Definitions sharing one name in one file: a class or trait and its
    /// companion object, or a single definition.
    Defs(Vec<DefRef>),
    /// An instance of the class, or of an unknown type for the reason.
    Value(Res<DefRef>),
    External,
}

/// A qualifier can be revisited by every later wildcard in its scope.
/// Within one query, only the current (overlay) file uses the `None` key.
type PathMemo = RefCell<HashMap<(Option<usize>, u32), Val>>;

#[derive(Clone, Copy)]
struct Ctx<'a> {
    path: &'a Path,
    syntax: &'a Syntax,
    /// The input whose bytes these are; `None` for a base-mode site whose
    /// current source differs from the input at its path.
    file: Option<usize>,
    qualifiers: &'a PathMemo,
}

impl ScalaResolver {
    fn site_syntax(&self, site: &UseSite<'_>) -> (Option<Arc<Syntax>>, Option<usize>) {
        if let Some(&at) = self.by_path.get(site.path)
            && self.files[at].hash == site.source.hash()
        {
            return (self.files[at].syntax.clone(), Some(at));
        }
        let mut memo = self.sites.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let syntax = memo.entry(site.source.hash().to_string()).or_insert_with(|| facts::parse(site.source.source()).map(Arc::new)).clone();
        (syntax, None)
    }

    fn input_ctx<'a>(&'a self, file: usize, qualifiers: &'a PathMemo) -> Option<Ctx<'a>> {
        let entry = &self.files[file];
        entry.syntax.as_deref().map(|syntax| Ctx { path: &entry.path, syntax, file: Some(file), qualifiers })
    }

    fn def(&self, at: &DefRef) -> &Def {
        let facts = &self.files[at.file].syntax.as_ref().expect("a parsed definition").facts;
        let mut def = &facts.defs[at.path[0]];
        for &index in &at.path[1..] {
            def = &def.members[index];
        }
        def
    }

    /// A bare type name can only take an import from the type namespace.
    fn import_binding(&self, val: Val, bare_type: bool) -> Option<Val> {
        match val {
            Val::Defs(mut found) if bare_type => {
                found.retain(|at| matches!(self.def(at).kind, DefKind::Class | DefKind::Trait | DefKind::Enum | DefKind::Type));
                (!found.is_empty()).then_some(Val::Defs(found))
            }
            val => Some(val),
        }
    }

    fn target(&self, at: &DefRef) -> Res<Target> {
        let entry = &self.files[at.file];
        let qualified = entry.records.get(&self.def(at).name_start).ok_or(Limit::UnsupportedForm)?;
        Ok(Target { path: entry.path.clone(), qualified_name: qualified.clone() })
    }

    /// The top-level definitions named `name` of one input file.
    fn file_defs(&self, file: usize, name: &str) -> Vec<DefRef> {
        let Some(syntax) = &self.files[file].syntax else { return Vec::new() };
        syntax
            .facts
            .defs
            .iter()
            .enumerate()
            .filter(|(_, def)| def.name == name && def.kind != DefKind::Extension)
            .map(|(index, _)| DefRef { file, path: vec![index] })
            .collect()
    }

    /// The definitions named `name` in `package`: one file's, or limited.
    fn package_defs(&self, package: &str, name: &str) -> Res<Option<Val>> {
        let files = self.packages.get(package).map(Vec::as_slice).unwrap_or_default();
        let found: Vec<DefRef> = files.iter().flat_map(|&file| self.file_defs(file, name)).collect();
        let distinct: BTreeSet<usize> = found.iter().map(|at| at.file).collect();
        match distinct.len() {
            0 => {
                let opaque = files.iter().any(|&file| {
                    self.files[file].syntax.as_ref().is_some_and(|syntax| syntax.facts.packaging || syntax.facts.top_exports)
                });
                if opaque { Err(Limit::UnsupportedForm) } else { Ok(None) }
            }
            1 => Ok(Some(Val::Defs(found))),
            _ => Err(Limit::AmbiguousBinding),
        }
    }

    fn is_package(&self, path: &str) -> bool {
        self.prefixes.contains(path)
    }

    /// The members named `name` of a definition's template.
    fn members(&self, at: &DefRef, name: &str) -> Vec<DefRef> {
        self.def(at)
            .members
            .iter()
            .enumerate()
            .filter(|(_, member)| member.name == name)
            .map(|(index, _)| {
                let mut path = at.path.clone();
                path.push(index);
                DefRef { file: at.file, path }
            })
            .collect()
    }

    /// Whether the package declares a `given`, an `implicit` definition or an
    /// `extension`, any of which can supply a member a class does not
    /// declare.
    fn has_conversions(&self) -> bool {
        self.files.iter().filter_map(|file| file.syntax.as_ref()).any(|syntax| syntax.facts.conversions)
    }

    /// Local, template and same-file definitions outrank imports.
    fn lexical_name(&self, ctx: &Ctx<'_>, node: Node<'_>, name: &str, depth: usize) -> Res<Option<Val>> {
        let source = ctx.syntax.text.as_str();
        match local_binding(node, name, source) {
            Some(Local::Typed(written)) => return Ok(Some(Val::Value(self.resolve_type(ctx, written, depth)))),
            Some(Local::Value(value)) => return Ok(Some(Val::Value(self.value_type(ctx, value, depth)))),
            Some(Local::Opaque) => return Ok(Some(Val::Value(Err(Limit::UnwrittenReceiverType)))),
            None => {}
        }
        if let Some(found) = self.template_member(ctx, node, name)? {
            return Ok(Some(found));
        }
        if ctx.syntax.facts.defs.iter().any(|def| def.name == name && def.kind != DefKind::Extension) {
            return Ok(Some(match ctx.file {
                Some(file) => Val::Defs(self.file_defs(file, name)),
                None => Val::External,
            }));
        }
        Ok(None)
    }

    /// The import binding and whether an outside wildcard could supply
    /// the name if lookup must continue into the package.
    fn imported_name(
        &self,
        ctx: &Ctx<'_>,
        node: Node<'_>,
        name: &str,
        route: &mut Vec<RouteStep>,
        depth: usize,
    ) -> Res<(Option<Val>, bool)> {
        let pos = node.start_byte() as u32;
        let bare_type = node.kind() == "type_identifier";
        let mut visible: Vec<&Clause> = ctx.syntax.facts.imports.iter()
            .filter(|clause| clause.statement.start_byte < pos && (pos as usize) < clause.scope.1)
            .collect();
        visible.sort_by_key(|clause| (Reverse(clause.scope.0), clause.scope.1));
        let mut wildcard = None;
        let mut outside = false;
        for scope in visible.chunk_by(|left, right| left.scope == right.scope) {
            let mut named = None;
            for clause in scope {
                for selector in clause.selectors.iter().filter(|selector| selector.bound.as_deref() == Some(name)) {
                    let head = self.clause_qualifier(ctx, clause, depth)?;
                    if let Some(val) = self.import_binding(self.select(ctx, head, &selector.name, depth)?, bare_type) {
                        record_import(&mut named, val, clause)?;
                    }
                }
            }
            if let Some((val, clause)) = named {
                // An outer explicit import and a nearer wildcard of a
                // different declaration do not shadow one another.
                if outside || wildcard.as_ref().is_some_and(|(known, _)| *known != val) {
                    return Err(Limit::AmbiguousBinding);
                }
                route.push(RouteStep { kind: RouteKind::Import, path: ctx.path.to_path_buf(), span: clause.statement.clone() });
                return Ok((Some(val), false));
            }
            if wildcard.is_some() {
                continue;
            }
            for clause in scope.iter().copied().filter(|clause| clause.wildcard) {
                if clause.selectors.iter().any(|selector| selector.name == name) {
                    continue;
                }
                match self.clause_qualifier(ctx, clause, depth)? {
                    Val::External => outside = true,
                    prefix => {
                        let candidate = self.import_binding(self.select(ctx, prefix, name, depth)?, bare_type);
                        if let Some(val) = candidate.filter(|val| *val != Val::External) {
                            record_import(&mut wildcard, val, clause)?;
                        }
                    }
                }
            }
        }
        if let Some((val, clause)) = wildcard {
            if outside {
                return Err(Limit::AmbiguousBinding);
            }
            route.push(RouteStep { kind: RouteKind::Glob, path: ctx.path.to_path_buf(), span: clause.statement.clone() });
            return Ok((Some(val), false));
        }
        Ok((None, outside))
    }

    /// The lookup of an unqualified name at `node`.
    fn name_at(&self, ctx: &Ctx<'_>, node: Node<'_>, name: &str, route: &mut Vec<RouteStep>, depth: usize) -> Res<Val> {
        if let Some(val) = self.lexical_name(ctx, node, name, depth)? {
            return Ok(val);
        }
        let (imported, outside) = self.imported_name(ctx, node, name, route, depth)?;
        if let Some(val) = imported {
            return Ok(val);
        }
        // The package's other files, innermost package first.
        for package in ctx.syntax.facts.open_packages.iter().rev() {
            if let Some(val) = self.package_defs(package, name)? {
                if outside {
                    return Err(Limit::AmbiguousBinding);
                }
                if let Val::Defs(found) = &val
                    && let Some(at) = found.first()
                    && let Some(clause) = self.files[at.file].syntax.as_ref().and_then(|syntax| syntax.facts.package_clause.clone())
                {
                    route.push(RouteStep { kind: RouteKind::Module, path: self.files[at.file].path.clone(), span: clause });
                }
                return Ok(val);
            }
        }
        if self.is_package(name) {
            return Ok(Val::Package(name.to_string()));
        }
        Ok(Val::External)
    }

    /// A member of an enclosing template (`this.name` or the object's own
    /// member), innermost first, or a limit when a template inherits members
    /// the model does not enumerate. `None` lets the lookup continue
    /// outside.
    fn template_member(&self, ctx: &Ctx<'_>, node: Node<'_>, name: &str) -> Res<Option<Val>> {
        let mut chain: Vec<Node<'_>> = Vec::new();
        let mut current = node;
        while let Some(parent) = current.parent() {
            if matches!(current.kind(), "template_body" | "enum_body")
                && matches!(parent.kind(), "class_definition" | "object_definition" | "trait_definition" | "enum_definition")
            {
                chain.push(parent);
            }
            current = parent;
        }
        if chain.is_empty() {
            return Ok(None);
        }
        chain.reverse();
        let facts = &ctx.syntax.facts;
        let mut path = Vec::new();
        let mut defs: &[Def] = &facts.defs;
        for definition in &chain {
            let start = definition.child_by_field_name("name").map(|name| name.start_byte() as u32);
            // A template inside a block is a local definition the facts do
            // not place.
            let index = defs.iter().position(|def| Some(def.name_start) == start).ok_or(Limit::UnmodeledScopeRule)?;
            path.push(index);
            defs = &defs[index].members;
        }
        for depth in (1..=path.len()).rev() {
            let mut def = &facts.defs[path[0]];
            for &index in &path[1..depth] {
                def = &def.members[index];
            }
            if def.members.iter().any(|member| member.name == name) {
                let Some(file) = ctx.file else { return Ok(Some(Val::External)) };
                let found = self.members(&DefRef { file, path: path[..depth].to_vec() }, name);
                return match found.as_slice() {
                    [_] => Ok(Some(Val::Defs(found))),
                    _ => Err(Limit::MultipleMemberCandidates),
                };
            }
            if def.inherits {
                return Err(Limit::UnmodeledScopeRule);
            }
        }
        Ok(None)
    }

    /// The qualifier of an import or export at its statement's position.
    fn clause_qualifier(&self, ctx: &Ctx<'_>, clause: &Clause, depth: usize) -> Res<Val> {
        let span = &clause.statement;
        let key = (ctx.file, span.start_byte);
        if let Some(found) = ctx.qualifiers.borrow().get(&key) {
            return Ok(found.clone());
        }
        let range = (span.start_byte as usize, span.end_byte as usize);
        let node = ctx.syntax.tree.root_node().descendant_for_byte_range(range.0, range.1).ok_or(Limit::UnsupportedForm)?;
        let result = self.path(ctx, outermost(node, range), &clause.prefix, depth)?;
        ctx.qualifiers.borrow_mut().insert(key, result.clone());
        Ok(result)
    }

    /// A written import or export path (`demo.geo`). A lexical qualifier
    /// wins over the package fallback. A package-relative and absolute
    /// path head that both exist without a lexical qualifier are ambiguous.
    fn path(&self, ctx: &Ctx<'_>, statement: Node<'_>, segments: &[String], depth: usize) -> Res<Val> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let Some((head, rest)) = segments.split_first() else { return Ok(Val::External) };
        let mut val = if head == "_root_" {
            Val::Package(String::new())
        } else if let Some(val) = self.lexical_name(ctx, statement, head, depth + 1)? {
            val
        } else {
            let (imported, outside) = self.imported_name(ctx, statement, head, &mut Vec::new(), depth + 1)?;
            if let Some(val) = imported {
                val
            } else {
                let member = self.visible_member(ctx, head)?;
                let root = self.is_package(head);
                if outside && member.is_some() {
                    return Err(Limit::AmbiguousBinding);
                }
                match (member, root) {
                    (Some(Val::Package(found)), true) if found == *head => Val::Package(found),
                    (Some(_), true) => return Err(Limit::AmbiguousModuleRoute),
                    (Some(member), false) => member,
                    (None, true) => Val::Package(head.clone()),
                    (None, false) => Val::External,
                }
            }
        };
        for segment in rest {
            val = self.select(ctx, val, segment, depth)?;
        }
        Ok(val)
    }

    /// A definition or subpackage named `name` in an open package.
    fn visible_member(&self, ctx: &Ctx<'_>, name: &str) -> Res<Option<Val>> {
        for package in ctx.syntax.facts.open_packages.iter().rev() {
            if let Some(val) = self.package_defs(package, name)? {
                return Ok(Some(val));
            }
            let nested = if package.is_empty() { name.to_string() } else { format!("{package}.{name}") };
            if self.is_package(&nested) {
                return Ok(Some(Val::Package(nested)));
            }
        }
        Ok(None)
    }

    /// `head.name`.
    fn select(&self, ctx: &Ctx<'_>, head: Val, name: &str, depth: usize) -> Res<Val> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        match head {
            Val::Package(package) => {
                let nested = if package.is_empty() { name.to_string() } else { format!("{package}.{name}") };
                let defs = self.package_defs(&package, name)?;
                match (self.is_package(&nested), defs) {
                    (true, Some(_)) => Err(Limit::AmbiguousModuleRoute),
                    (true, None) => Ok(Val::Package(nested)),
                    (false, Some(val)) => Ok(val),
                    (false, None) => Ok(Val::External),
                }
            }
            Val::Defs(found) => {
                let Some(object) = found.iter().find(|at| matches!(self.def(at).kind, DefKind::Object | DefKind::Enum)) else {
                    return match found.first().map(|at| self.def(at).kind) {
                        Some(DefKind::Val | DefKind::Def) => Err(Limit::UnwrittenReceiverType),
                        _ => Ok(Val::External),
                    };
                };
                self.object_member(object, name, ctx.qualifiers, depth)
            }
            Val::Value(typed) => self.instance_member(&typed?, name),
            Val::External => Ok(Val::External),
        }
    }

    /// A member of an object: its own unique definition, else a definite
    /// export of its template.
    fn object_member(&self, object: &DefRef, name: &str, qualifiers: &PathMemo, depth: usize) -> Res<Val> {
        let found = self.members(object, name);
        match found.as_slice() {
            [_] => return Ok(Val::Defs(found)),
            [_, _, ..] => return Err(Limit::MultipleMemberCandidates),
            [] => {}
        }
        if let Some((val, _)) = self.exported(object, name, qualifiers, depth)? {
            return Ok(val);
        }
        if self.def(object).inherits { Err(Limit::UnsupportedForm) } else { Ok(Val::External) }
    }

    /// What `object`'s `export` clauses forward as `name`, with the export
    /// statement.
    fn exported(&self, object: &DefRef, name: &str, qualifiers: &PathMemo, depth: usize) -> Res<Option<(Val, TextSpan)>> {
        let def = self.def(object);
        let entry = &self.files[object.file];
        let ctx = self.input_ctx(object.file, qualifiers).ok_or(Limit::UnsupportedForm)?;
        let mut found: Vec<(Val, TextSpan)> = Vec::new();
        for clause in &def.exports {
            if clause.joined {
                return Err(Limit::UnsupportedForm);
            }
            let explicit = clause.selectors.iter().find(|selector| selector.bound.as_deref() == Some(name));
            let hidden = clause.selectors.iter().any(|selector| selector.name == name);
            let original = match explicit {
                Some(selector) => selector.name.clone(),
                None if clause.wildcard && !hidden => name.to_string(),
                None => continue,
            };
            // Only a clause the re-export report reads as definite is
            // followed, with its condition.
            let span = &clause.statement;
            let overlaps = |other: &TextSpan| other.start_byte < span.end_byte && span.start_byte < other.end_byte;
            if entry.export_limits.iter().any(overlaps) {
                return Err(Limit::UnsupportedForm);
            }
            let entries: Vec<&ReexportEntry> = entry.exports.iter().filter(|forward| overlaps(&forward.statement_span)).collect();
            if entries.is_empty() {
                return Err(Limit::UnsupportedForm);
            }
            if entries.iter().any(|forward| forward.conditional) {
                return Err(Limit::ConditionalDeclaration);
            }
            let prefix = self.clause_qualifier(&ctx, clause, depth + 1)?;
            let val = self.select(&ctx, prefix, &original, depth + 1)?;
            if val == Val::External {
                continue;
            }
            found.push((val, span.clone()));
        }
        match found.as_slice() {
            [] => Ok(None),
            [_] => Ok(found.pop()),
            _ if found.iter().all(|(val, _)| *val == found[0].0) => Ok(found.into_iter().next()),
            _ => Err(Limit::AmbiguousBinding),
        }
    }

    /// A member of an instance of the class at `class`.
    fn instance_member(&self, class: &DefRef, name: &str) -> Res<Val> {
        let def = self.def(class);
        if def.kind == DefKind::Trait {
            return Err(Limit::MultipleMemberCandidates);
        }
        let found = self.members(class, name);
        match found.as_slice() {
            [one] => {
                let member = self.def(one);
                let overridable = member.kind == DefKind::Def && !member.final_ && !def.final_;
                if overridable { Err(Limit::MultipleMemberCandidates) } else { Ok(Val::Defs(found)) }
            }
            [_, _, ..] => Err(Limit::MultipleMemberCandidates),
            [] if def.inherits || self.has_conversions() => Err(Limit::UnsupportedForm),
            [] => Ok(Val::External),
        }
    }

    /// The class a written type names.
    fn resolve_type(&self, ctx: &Ctx<'_>, written: Node<'_>, depth: usize) -> Res<DefRef> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let source = ctx.syntax.text.as_str();
        let val = match written.kind() {
            "type_identifier" => self.name_at(ctx, written, &bare(written, source), &mut Vec::new(), depth + 1)?,
            "generic_type" => {
                return self.resolve_type(ctx, written.child_by_field_name("type").ok_or(Limit::UnwrittenReceiverType)?, depth);
            }
            "stable_type_identifier" => {
                let segments = stable_segments(written, source);
                self.qualified(ctx, written, &segments, depth)?
            }
            _ => return Err(Limit::UnwrittenReceiverType),
        };
        let Val::Defs(found) = val else { return Err(Limit::UnwrittenReceiverType) };
        if let Some(class) = found.iter().find(|at| matches!(self.def(at).kind, DefKind::Class | DefKind::Trait)) {
            return Ok(class.clone());
        }
        match found.first() {
            Some(at) if self.def(at).kind == DefKind::Type => {
                let range = self.def(at).alias.ok_or(Limit::UnwrittenReceiverType)?;
                let ctx = self.input_ctx(at.file, ctx.qualifiers).ok_or(Limit::UnsupportedForm)?;
                let node = ctx.syntax.tree.root_node().descendant_for_byte_range(range.0, range.1).ok_or(Limit::UnsupportedForm)?;
                self.resolve_type(&ctx, outermost(node, range), depth + 1)
            }
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }

    /// The class `new T(…)` constructs.
    fn value_type(&self, ctx: &Ctx<'_>, value: Node<'_>, depth: usize) -> Res<DefRef> {
        if value.kind() != "instance_expression" {
            return Err(Limit::UnwrittenReceiverType);
        }
        let mut cursor = value.walk();
        let written = value
            .named_children(&mut cursor)
            .find(|child| matches!(child.kind(), "type_identifier" | "generic_type" | "stable_type_identifier"))
            .ok_or(Limit::UnwrittenReceiverType)?;
        self.resolve_type(ctx, written, depth)
    }

    /// A written qualified path (`a.b.C`): its head is looked up where it is
    /// written, the rest selected.
    fn qualified(&self, ctx: &Ctx<'_>, at: Node<'_>, segments: &[String], depth: usize) -> Res<Val> {
        let Some((head, rest)) = segments.split_first() else { return Err(Limit::UnsupportedForm) };
        let mut val = self.name_at(ctx, at, head, &mut Vec::new(), depth + 1)?;
        for segment in rest {
            val = self.select(ctx, val, segment, depth)?;
        }
        Ok(val)
    }

    fn expr(&self, ctx: &Ctx<'_>, node: Node<'_>, route: &mut Vec<RouteStep>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        match node.kind() {
            "identifier" => self.name_at(ctx, node, &bare(node, source), route, 0),
            "field_expression" => {
                let (Some(value), Some(field)) = (node.child_by_field_name("value"), node.child_by_field_name("field")) else {
                    return Err(Limit::UnsupportedForm);
                };
                let head = self.expr(ctx, value, route)?;
                self.select(ctx, head, &bare(field, source), 0)
            }
            "instance_expression" => Ok(Val::Value(self.value_type(ctx, node, 0))),
            "parenthesized_expression" => self.expr(ctx, node.named_child(0).ok_or(Limit::UnsupportedForm)?, route),
            _ => Ok(Val::Value(Err(Limit::UnwrittenReceiverType))),
        }
    }

    fn evaluate(&self, ctx: &Ctx<'_>, node: Node<'_>, route: &mut Vec<RouteStep>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        let name = bare(node, source);
        let Some(parent) = node.parent() else { return Err(Limit::UnsupportedForm) };
        if let Some(statement) = ancestor(node, &["import_declaration", "export_declaration"]) {
            return self.import_occurrence(ctx, statement, node, route);
        }
        match parent.kind() {
            "field_expression" if parent.child_by_field_name("field") == Some(node) => self.expr(ctx, parent, route),
            "stable_identifier" | "stable_type_identifier" => {
                let mut top = parent;
                while let Some(up) = top.parent().filter(|up| matches!(up.kind(), "stable_identifier" | "stable_type_identifier")) {
                    top = up;
                }
                let all = stable_segments(top, source);
                let upto = stable_position(top, node);
                self.qualified(ctx, top, &all[..=upto.min(all.len().saturating_sub(1))], 0)
            }
            "package_identifier" | "package_clause" => Ok(Val::External),
            _ => self.name_at(ctx, node, &name, route, 0),
        }
    }

    /// A name inside an import or export clause: a selector (or the last
    /// path segment) is the definition it imports; a qualifier segment is a
    /// package or object, never the seed itself.
    fn import_occurrence(&self, ctx: &Ctx<'_>, statement: Node<'_>, node: Node<'_>, route: &mut Vec<RouteStep>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        let mut tokens = statement.walk();
        if statement.children(&mut tokens).any(|child| child.kind() == ",") {
            return Err(Limit::UnsupportedForm);
        }
        let mut cursor = statement.walk();
        let path: Vec<Node<'_>> = statement.children_by_field_name("path", &mut cursor).filter(|part| part.kind() == "identifier").collect();
        let selected = node.parent().is_some_and(|parent| {
            matches!(parent.kind(), "arrow_renamed_identifier" | "as_renamed_identifier") && parent.child_by_field_name("name") == Some(node)
                || parent.kind() == "namespace_selectors"
        });
        let mut inner = statement.walk();
        let has_tail = statement.named_children(&mut inner).any(|child| matches!(child.kind(), "namespace_selectors" | "namespace_wildcard"));
        let last = !has_tail && path.last() == Some(&node);
        let segments: Vec<String> = path.iter().map(|part| bare(*part, source)).collect();
        let prefix: &[String] = if selected {
            &segments
        } else if last {
            &segments[..segments.len() - 1]
        } else {
            let at = path.iter().position(|part| *part == node).ok_or(Limit::UnsupportedForm)?;
            return self.path(ctx, statement, &segments[..=at], 0);
        };
        let head = self.path(ctx, statement, prefix, 0)?;
        let found = self.select(ctx, head, &bare(node, source), 0)?;
        if matches!(found, Val::Defs(_)) {
            route.push(RouteStep {
                kind: if statement.kind() == "export_declaration" { RouteKind::Reexport } else { RouteKind::Import },
                path: ctx.path.to_path_buf(),
                span: crate::file::extract::text_span_for_node(statement),
            });
        }
        Ok(found)
    }
}

/// Distinct bindings at the same precedence and scope are ambiguous.
fn record_import<'a>(found: &mut Option<(Val, &'a Clause)>, candidate: Val, clause: &'a Clause) -> Res<()> {
    match found {
        Some((known, _)) if *known != candidate => Err(Limit::AmbiguousBinding),
        Some(_) => Ok(()),
        None => {
            *found = Some((candidate, clause));
            Ok(())
        }
    }
}

fn ancestor<'t>(node: Node<'t>, kinds: &[&str]) -> Option<Node<'t>> {
    let mut current = node.parent();
    while let Some(up) = current {
        if kinds.contains(&up.kind()) {
            return Some(up);
        }
        current = up.parent();
    }
    None
}

/// The node of `range` (the outermost with exactly that extent).
fn outermost(mut node: Node<'_>, range: (usize, usize)) -> Node<'_> {
    while let Some(parent) = node.parent().filter(|parent| parent.start_byte() == range.0 && parent.end_byte() == range.1) {
        node = parent;
    }
    node
}

/// The identifiers of a stable path (`a.b.C`), in order.
fn stable_segments(node: Node<'_>, source: &str) -> Vec<String> {
    stable_nodes(node).into_iter().map(|part| bare(part, source)).collect()
}

fn stable_nodes(node: Node<'_>) -> Vec<Node<'_>> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "stable_identifier" | "stable_type_identifier" => out.extend(stable_nodes(child)),
            "identifier" | "type_identifier" => out.push(child),
            _ => {}
        }
    }
    out
}

fn stable_position(top: Node<'_>, node: Node<'_>) -> usize {
    stable_nodes(top).iter().position(|part| *part == node).unwrap_or(usize::MAX)
}

impl PackageResolver for ScalaResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let (Some(syntax), file) = self.site_syntax(site) else { return Lookup::Limited(Limit::UnsupportedForm) };
        let qualifiers = PathMemo::default();
        let ctx = Ctx { path: site.path, syntax: &syntax, file, qualifiers: &qualifiers };
        let (start, end) = (occurrence.span.start_byte as usize, occurrence.span.end_byte as usize);
        let Some(node) = syntax.tree.root_node().descendant_for_byte_range(start, end) else {
            return Lookup::Limited(Limit::UnsupportedForm);
        };
        if bare(node, &syntax.text) != occurrence.target.name.trim_matches('`') {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        if syntax.facts.packaging {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        let mut route = Vec::new();
        let found = self.evaluate(&ctx, node, &mut route).and_then(|val| match val {
            Val::Defs(found) => found.first().map(|at| self.target(at)).transpose(),
            _ => Ok(None),
        });
        match found {
            Ok(Some(target)) => Lookup::Unique { target, route },
            Ok(None) => Lookup::Missing,
            Err(limit) => Lookup::Limited(limit),
        }
    }

    fn exposed_names(&self, target: &Target) -> Vec<String> {
        let mut names = BTreeSet::new();
        let qualifiers = PathMemo::default();
        for (file, entry) in self.files.iter().enumerate() {
            let Some(syntax) = &entry.syntax else { continue };
            let mut stack: Vec<Vec<usize>> = (0..syntax.facts.defs.len()).map(|index| vec![index]).collect();
            while let Some(path) = stack.pop() {
                let at = DefRef { file, path };
                let def = self.def(&at);
                for index in 0..def.members.len() {
                    let mut nested = at.path.clone();
                    nested.push(index);
                    stack.push(nested);
                }
                for clause in &def.exports {
                    for selector in &clause.selectors {
                        let Some(bound) = &selector.bound else { continue };
                        if bound == &selector.name {
                            continue;
                        }
                        if let Ok(Some((Val::Defs(found), _))) = self.exported(&at, bound, &qualifiers, 0)
                            && found.first().and_then(|at| self.target(at).ok()).as_ref() == Some(target)
                        {
                            names.insert(bound.clone());
                        }
                    }
                }
            }
        }
        names.into_iter().collect()
    }
}
