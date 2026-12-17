//! The Swift package resolver: modules from the conventional SwiftPM layout
//! (`Sources/<module>/…`, `Tests/<module>/…` beside `Package.swift`), and
//! name, module-qualified and member lookups over them.
//!
//! A use sees its own module's top-level declarations first, then the
//! declarations its file's imports of other package modules make visible
//! (`public`/`open`, or `internal` through `@testable`), including what a
//! literal `@_exported import` forwards. A `Package.swift` that sets a
//! target's `path:`, `sources:`, `exclude:` or `resources:` describes a
//! layout this model does not follow and disables the resolver, as does a
//! manifest that parses only with syntax recovery. Members resolve only from a written
//! nominal type: an annotation, an initializer call or `self`. User
//! contract: `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rayon::prelude::*;
use tree_sitter::Node;

use facts::{Access, Local, Syntax, TypeKind, local_binding, text};

use super::config::ConfigLimit;
use super::resolver::{DisabledResolver, Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::package::manifest::SourceLocation;
use crate::shared::{Occurrence, ProgrammingLanguage, SymbolScope};

use ResolutionLimit as Limit;

type Res<T> = Result<T, Limit>;

/// Forwarding hops followed before a route is declined as unsupported.
const MAX_DEPTH: usize = 16;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    let manifest_name = |path: &Path| path.file_name().is_some_and(|name| name == "Package.swift");
    if let Some(limit) = cx.config.unreadable.iter().find(|limit| manifest_name(&limit.path)) {
        return Box::new(DisabledResolver { limits: vec![limit.clone()] });
    }
    let manifest = cx.config.get("Package.swift");
    if let Some(file) = manifest
        && let Some(limit) = custom_layout(&file.path, &file.bytes).or_else(|| recovered_manifest(&file.path, &file.bytes))
    {
        return Box::new(DisabledResolver { limits: vec![limit] });
    }
    let root = cx.scope.root.as_path();
    let files: Vec<SwiftFile> = cx
        .files
        .par_iter()
        .map(|input| SwiftFile {
            path: input.path.to_path_buf(),
            hash: input.source.hash().to_string(),
            module: if manifest.is_some() { module_of(root, input.path) } else { None },
            syntax: facts::parse(input.source.source()).map(Arc::new),
            forwarded: input
                .index
                .reexports
                .iter()
                .flat_map(|report| &report.entries)
                .map(|entry| (entry.statement_span.start_byte, entry.conditional))
                .collect(),
            records: input
                .index
                .symbols
                .iter()
                .filter(|record| record.scope != SymbolScope::Local)
                .filter_map(|record| Some((record.source.name_span.as_ref()?.start_byte, record.identity.qualified_name.clone())))
                .collect(),
        })
        .collect();
    let mut modules: HashMap<String, Vec<usize>> = HashMap::new();
    for (at, file) in files.iter().enumerate() {
        if let Some(module) = &file.module {
            modules.entry(module.clone()).or_default().push(at);
        }
    }
    Box::new(SwiftResolver {
        root: root.to_path_buf(),
        layout: manifest.is_some(),
        by_path: files.iter().enumerate().map(|(at, file)| (file.path.clone(), at)).collect(),
        files,
        modules,
        sites: Mutex::new(HashMap::new()),
    })
}

/// The module of a file in the conventional layout: `Sources/<module>/…`
/// or `Tests/<module>/…` under the scope root.
fn module_of(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = relative.iter().map(|part| part.to_string_lossy().into_owned()).collect();
    match parts.as_slice() {
        [group, module, _, ..] if group == "Sources" || group == "Tests" => Some(module.clone()),
        _ => None,
    }
}

/// The target arguments that change which files a target compiles: a custom
/// root, an explicit source list, or files taken out as excluded or as
/// resources. Any of them limits the conventional layout this model reads.
const LAYOUT_LABELS: &[&str] = &["path", "sources", "exclude", "resources"];

/// The first [`LAYOUT_LABELS`] argument of a target declaration
/// (`.target(name: "A", path: "Custom")`), as a limit; `.package(path:)` is
/// a dependency, not a layout. A label is a token and its colon another, so
/// layout or a comment between them (`path :`, `` `path`: ``) still counts.
/// A manifest that is not UTF-8 is not a Swift source, so it limits too.
fn custom_layout(path: &Path, bytes: &[u8]) -> Option<ConfigLimit> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Some(ConfigLimit {
            path: path.to_path_buf(),
            pointer: String::new(),
            location: None,
            reason: "is not UTF-8".to_string(),
        });
    };
    let code = blank_comments_and_strings(text);
    let bytes = code.as_bytes();
    let ident = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut at = 0;
    while at < bytes.len() {
        if !ident(bytes[at]) {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && ident(bytes[at]) {
            at += 1;
        }
        let word = &code[start..at];
        let mut after = at;
        let quoted = start > 0 && bytes[start - 1] == b'`' && bytes.get(after) == Some(&b'`');
        if quoted {
            after += 1;
        }
        while after < bytes.len() && bytes[after].is_ascii_whitespace() {
            after += 1;
        }
        if bytes.get(after) != Some(&b':') || !LAYOUT_LABELS.contains(&word) {
            continue;
        }
        if enclosing_call(&code[..start]).is_some_and(|call| call == "package") {
            continue;
        }
        let offset = if quoted { start - 1 } else { start };
        let location = biscuit_file::source_position(text, offset).map(|(line, column)| SourceLocation { line, column });
        return Some(ConfigLimit {
            path: path.to_path_buf(),
            pointer: word.to_string(),
            location,
            reason: format!("sets a target's `{word}:`, a custom layout that is not supported"),
        });
    }
    None
}

/// A limit for a UTF-8 manifest that Tree-sitter's Swift grammar parses
/// only with recovery (an unclosed target list, a stray token): its target
/// list cannot be read, so neither the conventional layout nor the label
/// scan of [`custom_layout`] is evidence. Located at the first error or
/// missing node; a manifest the parser could not read at all limits too,
/// unlocated, as does every manifest in a build without the Swift grammar.
/// A non-UTF-8 manifest is [`custom_layout`]'s limit.
fn recovered_manifest(path: &Path, bytes: &[u8]) -> Option<ConfigLimit> {
    let text = std::str::from_utf8(bytes).ok()?;
    let Ok(grammar) = ProgrammingLanguage::Swift.tree_sitter_language() else {
        return Some(ConfigLimit {
            path: path.to_path_buf(),
            pointer: String::new(),
            location: None,
            reason: "is not read: this build omits the Swift grammar".to_string(),
        });
    };
    let mut parser = tree_sitter::Parser::new();
    let tree = parser.set_language(&grammar).ok().and_then(|()| parser.parse(text, None));
    let error = match &tree {
        Some(tree) if !tree.root_node().has_error() => return None,
        Some(tree) => first_error(tree.root_node()),
        None => None,
    };
    let location = error
        .and_then(|offset| biscuit_file::source_position(text, offset))
        .map(|(line, column)| SourceLocation { line, column });
    Some(ConfigLimit {
        path: path.to_path_buf(),
        pointer: String::new(),
        location,
        reason: "has a syntax error, so its target layout is not read".to_string(),
    })
}

/// The start byte of the first error or missing node under `node`, in
/// document order.
fn first_error(node: Node<'_>) -> Option<usize> {
    if node.is_error() || node.is_missing() {
        return Some(node.start_byte());
    }
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
    children.into_iter().filter(|child| child.has_error() || child.is_missing()).find_map(first_error)
}

/// `text` with comments and string literals (multi-line, raw and
/// interpolated ones included) replaced by spaces, newlines kept, so byte
/// offsets and lines are kept. Block comments nest, as in Swift.
fn blank_comments_and_strings(text: &str) -> String {
    let mut blanker = Blanker { bytes: text.as_bytes(), out: text.as_bytes().to_vec() };
    blanker.code(0, false);
    blanker.out.into_iter().map(|byte| if byte.is_ascii() { char::from(byte) } else { ' ' }).collect()
}

struct Blanker<'a> {
    bytes: &'a [u8],
    out: Vec<u8>,
}

impl Blanker<'_> {
    fn blank(&mut self, from: usize, to: usize) {
        for byte in &mut self.out[from..to.min(self.bytes.len())] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }

    /// Code from `at` to the end, or, in an interpolation (`nested`), to
    /// just past the `)` that closes it; returns where it stopped.
    fn code(&mut self, mut at: usize, nested: bool) -> usize {
        let mut depth = 0usize;
        while at < self.bytes.len() {
            let start = at;
            let rest = &self.bytes[at..];
            if rest.starts_with(b"//") {
                while at < self.bytes.len() && self.bytes[at] != b'\n' {
                    at += 1;
                }
                self.blank(start, at);
            } else if rest.starts_with(b"/*") {
                at = self.block_comment(at);
                self.blank(start, at);
            } else if let Some(hashes) = string_start(rest) {
                at = self.string(at, hashes);
                self.blank(start, at);
            } else {
                match self.bytes[at] {
                    b'(' if nested => depth += 1,
                    b')' if nested && depth == 0 => return at + 1,
                    b')' if nested => depth -= 1,
                    _ => {}
                }
                at += 1;
            }
        }
        at
    }

    /// Past the end of the (nested) block comment at `at`.
    fn block_comment(&self, mut at: usize) -> usize {
        let mut depth = 0usize;
        while at < self.bytes.len() {
            if self.bytes[at..].starts_with(b"/*") {
                depth += 1;
                at += 2;
            } else if self.bytes[at..].starts_with(b"*/") {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    break;
                }
            } else {
                at += 1;
            }
        }
        at
    }

    /// Past the end of the string literal at `at`, opened by `hashes` `#`s.
    fn string(&mut self, at: usize, hashes: usize) -> usize {
        let mut at = at + hashes;
        let multiline = self.bytes[at..].starts_with(b"\"\"\"");
        let quotes = if multiline { 3 } else { 1 };
        at += quotes;
        let closes = |rest: &[u8]| {
            rest.len() >= quotes + hashes
                && rest[..quotes].iter().all(|byte| *byte == b'"')
                && rest[quotes..quotes + hashes].iter().all(|byte| *byte == b'#')
        };
        while at < self.bytes.len() {
            let rest = &self.bytes[at..];
            if closes(rest) {
                return at + quotes + hashes;
            }
            if !multiline && rest[0] == b'\n' {
                return at;
            }
            if rest[0] == b'\\' && rest[1..].len() >= hashes && rest[1..=hashes].iter().all(|byte| *byte == b'#') {
                at += 1 + hashes;
                if self.bytes.get(at) == Some(&b'(') {
                    at = self.code(at + 1, true);
                } else {
                    at += 1;
                }
                continue;
            }
            at += 1;
        }
        at
    }
}

/// The number of `#`s opening a string literal at the start of `rest`
/// (`"…"`, `#"…"#`), or `None` when none starts there.
fn string_start(rest: &[u8]) -> Option<usize> {
    let hashes = rest.iter().take_while(|byte| **byte == b'#').count();
    (rest.get(hashes) == Some(&b'"')).then_some(hashes)
}

/// The name of the innermost unclosed call before the end of `code`
/// (layout between the name and its parenthesis allowed).
fn enclosing_call(code: &str) -> Option<&str> {
    let bytes = code.as_bytes();
    let mut depth = 0usize;
    for at in (0..bytes.len()).rev() {
        match bytes[at] {
            b')' | b']' => depth += 1,
            b'(' | b'[' if depth > 0 => depth -= 1,
            b'(' => {
                let name_end = code[..at].trim_end().len();
                let name_start = code[..name_end].rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |found| found + 1);
                return Some(&code[name_start..name_end]);
            }
            _ => {}
        }
    }
    None
}

struct SwiftFile {
    path: PathBuf,
    hash: String,
    module: Option<String>,
    syntax: Option<Arc<Syntax>>,
    /// The re-export report's `@_exported import` statements (by start) and
    /// whether each is conditional.
    forwarded: HashMap<u32, bool>,
    /// Item and member records by name-token start: in-file qualified names.
    records: HashMap<u32, String>,
}

struct SwiftResolver {
    root: PathBuf,
    /// A `Package.swift` declares the conventional layout.
    layout: bool,
    files: Vec<SwiftFile>,
    by_path: HashMap<PathBuf, usize>,
    modules: HashMap<String, Vec<usize>>,
    sites: Mutex<HashMap<String, Option<Arc<Syntax>>>>,
}

/// A nominal type: its input file and index in that file's types.
/// A member and the index of the file that declares it.
type Placed = (usize, facts::Member);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TypeRef {
    file: usize,
    ty: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Val {
    /// A declaration (top level or member): its file and name-token start.
    Decl { file: usize, name_start: u32 },
    Type(TypeRef),
    Module(String),
    /// A value of the type, or of an unknown type for the reason.
    Value(Res<TypeRef>),
    External,
}

#[derive(Clone, Copy)]
struct Ctx<'a> {
    path: &'a Path,
    syntax: &'a Syntax,
    module: Option<&'a str>,
}

/// One declaration found by a lookup, with the route that reached it.
type Found = (Val, Vec<RouteStep>);

impl SwiftResolver {
    fn site_syntax(&self, site: &UseSite<'_>) -> Option<Arc<Syntax>> {
        if let Some(&at) = self.by_path.get(site.path)
            && self.files[at].hash == site.source.hash()
        {
            return self.files[at].syntax.clone();
        }
        let mut memo = self.sites.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        memo.entry(site.source.hash().to_string())
            .or_insert_with(|| facts::parse(site.source.source()).map(Arc::new))
            .clone()
    }

    fn input_ctx(&self, file: usize) -> Option<Ctx<'_>> {
        let entry = &self.files[file];
        entry.syntax.as_deref().map(|syntax| Ctx { path: &entry.path, syntax, module: entry.module.as_deref() })
    }

    fn target(&self, file: usize, name_start: u32) -> Res<Target> {
        let entry = &self.files[file];
        let qualified = entry.records.get(&name_start).ok_or(Limit::UnsupportedForm)?;
        Ok(Target::named(entry.path.clone(), qualified.clone()))
    }

    fn decl_val(&self, file: usize, top: &facts::Top) -> Val {
        match top.ty {
            Some(ty) => Val::Type(TypeRef { file, ty }),
            None => Val::Decl { file, name_start: top.name_start },
        }
    }

    /// The top-level declarations named `name` that `module` exposes to a
    /// use in `from` (`None`: another module, so `public` only, or `internal`
    /// too when `testable`).
    fn module_decls(&self, module: &str, name: &str, from: Option<&Path>, testable: bool) -> Vec<(usize, &facts::Top)> {
        let mut found = Vec::new();
        for &file in self.modules.get(module).map(Vec::as_slice).unwrap_or_default() {
            let entry = &self.files[file];
            let Some(syntax) = &entry.syntax else { continue };
            for top in syntax.facts.top.iter().filter(|top| top.name == name) {
                let visible = match (from, top.access) {
                    (Some(path), Access::Private | Access::FilePrivate) => path == entry.path,
                    (Some(_), _) => true,
                    (None, Access::Public | Access::Package) => true,
                    (None, Access::Internal) => testable,
                    (None, _) => false,
                };
                if visible {
                    found.push((file, top));
                }
            }
        }
        found
    }

    /// One declaration among `found`, or the reason there is not one.
    fn single(&self, found: &[(usize, &facts::Top)]) -> Res<Option<Val>> {
        match found {
            [] => Ok(None),
            _ if found.iter().any(|(_, top)| top.conditional) => Err(Limit::ConditionalDeclaration),
            [(file, top)] => Ok(Some(self.decl_val(*file, top))),
            _ => Err(Limit::AmbiguousBinding),
        }
    }

    /// What another module `module` exposes as `name`: its own public
    /// declarations, then what its `@_exported import`s forward.
    fn exported(&self, module: &str, name: &str, testable: bool, depth: usize) -> Res<Vec<Found>> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let mut found: Vec<Found> = Vec::new();
        if let Some(val) = self.single(&self.module_decls(module, name, None, testable))? {
            found.push((val, Vec::new()));
        }
        for &file in self.modules.get(module).map(Vec::as_slice).unwrap_or_default() {
            let entry = &self.files[file];
            let Some(syntax) = &entry.syntax else { continue };
            for import in syntax.facts.imports.iter().filter(|import| import.exported && import.module != module) {
                if !self.modules.contains_key(&import.module) || import.selected.as_deref().is_some_and(|selected| selected != name) {
                    continue;
                }
                let forwarded = self.exported(&import.module, name, false, depth + 1)?;
                if forwarded.is_empty() {
                    continue;
                }
                // Only an import the re-export report reads as forwarding
                // is followed, with its condition.
                match entry.forwarded.get(&import.statement.start_byte) {
                    None => return Err(Limit::UnsupportedForm),
                    Some(true) => return Err(Limit::ConditionalDeclaration),
                    Some(false) if import.conditional => return Err(Limit::ConditionalDeclaration),
                    Some(false) => {}
                }
                for (val, mut route) in forwarded {
                    route.insert(0, RouteStep { kind: RouteKind::Reexport, path: entry.path.clone(), span: import.statement.clone() });
                    found.push((val, route));
                }
            }
        }
        Ok(found)
    }

    /// The lookup of an unqualified name at `node`.
    fn name_at(&self, ctx: &Ctx<'_>, node: Node<'_>, name: &str, route: &mut Vec<RouteStep>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        match local_binding(node, name, source) {
            Some(Local::Typed(written)) => return Ok(Val::Value(self.resolve_type(ctx, written, 0))),
            Some(Local::Value(value)) => return Ok(Val::Value(self.value_type(ctx, value))),
            Some(Local::Opaque) => return Ok(Val::Value(Err(Limit::UnwrittenReceiverType))),
            Some(Local::Unmodeled) => return Err(Limit::UnmodeledScopeRule),
            None => {}
        }
        let module = ctx.module.ok_or(Limit::ModuleNotInTree)?;
        if let Some(member) = self.implicit_member(ctx, node, name, module)? {
            return Ok(member);
        }
        if let Some(val) = self.single(&self.module_decls(module, name, Some(ctx.path), true))? {
            return Ok(val);
        }
        let mut found: Vec<Found> = Vec::new();
        for import in ctx.syntax.facts.imports.iter().filter(|import| import.module != module) {
            if !self.modules.contains_key(&import.module) || import.selected.as_deref().is_some_and(|selected| selected != name) {
                continue;
            }
            let reached = self.exported(&import.module, name, import.testable, 0)?;
            if !reached.is_empty() && import.conditional {
                return Err(Limit::ConditionalDeclaration);
            }
            for (val, mut steps) in reached {
                steps.insert(0, RouteStep { kind: RouteKind::Import, path: ctx.path.to_path_buf(), span: import.statement.clone() });
                found.push((val, steps));
            }
        }
        let distinct: BTreeSet<String> = found.iter().map(|(val, _)| format!("{val:?}")).collect();
        match (found.into_iter().next(), distinct.len()) {
            (Some((val, steps)), 1) => {
                route.extend(steps);
                return Ok(val);
            }
            (Some(_), _) => return Err(Limit::AmbiguousBinding),
            (None, _) => {}
        }
        if name == module || ctx.syntax.facts.imports.iter().any(|import| import.module == name && self.modules.contains_key(name)) {
            return Ok(Val::Module(name.to_string()));
        }
        Ok(Val::External)
    }

    /// An unqualified name inside a type's own body is first an implicit
    /// `self` member: the member it uniquely names there, or a limit when
    /// the type inherits or is extended with a member the model does not
    /// place. `None` lets the lookup continue outside the type.
    fn implicit_member(&self, ctx: &Ctx<'_>, node: Node<'_>, name: &str, module: &str) -> Res<Option<Val>> {
        let source = ctx.syntax.text.as_str();
        let mut current = node;
        let mut on_type = false;
        while let Some(parent) = current.parent() {
            if parent.kind() == "function_declaration" && !on_type {
                on_type = is_static(parent, source);
            }
            let body = matches!(current.kind(), "class_body" | "enum_class_body" | "protocol_body");
            if body && matches!(parent.kind(), "class_declaration" | "protocol_declaration") {
                let mut cursor = parent.walk();
                if parent.children(&mut cursor).any(|child| child.kind() == "inheritance_specifier") {
                    return Err(Limit::UnmodeledScopeRule);
                }
                let extension = parent.child_by_field_name("declaration_kind").is_some_and(|kind| text(kind, source) == "extension");
                let Some(type_name) = parent.child_by_field_name("name") else { return Err(Limit::UnmodeledScopeRule) };
                let decls = self.module_decls(module, text(type_name, source), Some(ctx.path), true);
                let types: Vec<TypeRef> = decls.iter().filter_map(|(file, top)| top.ty.map(|ty| TypeRef { file: *file, ty })).collect();
                let [ty] = types.as_slice() else { return Err(Limit::UnmodeledScopeRule) };
                if self.types(*ty).inherits || extension {
                    return Err(Limit::UnmodeledScopeRule);
                }
                let (primary, extended) = self.members_named(*ty, name);
                if !primary.is_empty() || !extended.is_empty() {
                    return self.member(*ty, name, on_type).map(Some);
                }
            }
            current = parent;
        }
        Ok(None)
    }

    fn types(&self, ty: TypeRef) -> &facts::TypeDecl {
        &self.files[ty.file].syntax.as_ref().expect("a parsed type").facts.types[ty.ty]
    }

    /// The members named `name` of a type's own declaration, and of
    /// `extension`s of its name anywhere in the package.
    fn members_named(&self, ty: TypeRef, name: &str) -> (Vec<Placed>, Vec<Placed>) {
        let decl = self.types(ty);
        let primary = decl.members.iter().filter(|member| member.name == name).map(|member| (ty.file, member.clone())).collect();
        let mut extended = Vec::new();
        for (file, entry) in self.files.iter().enumerate() {
            let Some(syntax) = &entry.syntax else { continue };
            extended.extend(
                syntax
                    .facts
                    .extensions
                    .iter()
                    .filter(|(extended, member)| *extended == decl.name && member.name == name)
                    .map(|(_, member)| (file, member.clone())),
            );
        }
        (primary, extended)
    }

    /// The member `name` of `ty`, used on the type itself (`on_type`) or on
    /// an instance.
    fn member(&self, ty: TypeRef, name: &str, on_type: bool) -> Res<Val> {
        let decl = self.types(ty);
        if decl.kind == TypeKind::Protocol {
            return Err(Limit::MultipleMemberCandidates);
        }
        let (primary, extended) = self.members_named(ty, name);
        match (primary.as_slice(), extended.as_slice()) {
            ([], []) if decl.inherits => Err(Limit::UnsupportedForm),
            ([], []) => Ok(Val::External),
            ([], _) => Err(Limit::UnsupportedForm),
            ([(file, member)], []) => {
                if member.conditional {
                    return Err(Limit::ConditionalDeclaration);
                }
                if member.on_type != on_type {
                    return Ok(Val::External);
                }
                let overridable = decl.kind == TypeKind::Class && !decl.final_class && !member.fixed && !member.stored;
                if overridable {
                    return Err(Limit::MultipleMemberCandidates);
                }
                Ok(Val::Decl { file: *file, name_start: member.name_start })
            }
            _ => Err(Limit::MultipleMemberCandidates),
        }
    }

    /// The nominal type a written type names.
    fn resolve_type(&self, ctx: &Ctx<'_>, written: Node<'_>, depth: usize) -> Res<TypeRef> {
        if depth > MAX_DEPTH || written.kind() != "user_type" {
            return Err(Limit::UnwrittenReceiverType);
        }
        let mut cursor = written.walk();
        let parts: Vec<Node<'_>> = written.named_children(&mut cursor).filter(|part| part.kind() == "type_identifier").collect();
        let last = *parts.last().ok_or(Limit::UnwrittenReceiverType)?;
        let val = self.qualified_type(ctx, &parts, last)?;
        self.type_of(val, depth)
    }

    fn type_of(&self, val: Val, depth: usize) -> Res<TypeRef> {
        match val {
            Val::Type(ty) => Ok(ty),
            Val::Decl { file, name_start } => {
                let ctx = self.input_ctx(file).ok_or(Limit::UnsupportedForm)?;
                let top = ctx.syntax.facts.top.iter().find(|top| top.name_start == name_start);
                let range = top.and_then(|top| top.alias).ok_or(Limit::UnwrittenReceiverType)?;
                let mut node = ctx.syntax.tree.root_node().descendant_for_byte_range(range.0, range.1).ok_or(Limit::UnsupportedForm)?;
                while node.kind() != "user_type" {
                    node = node.parent().filter(|parent| parent.end_byte() <= range.1).ok_or(Limit::UnwrittenReceiverType)?;
                }
                self.resolve_type(&ctx, node, depth + 1)
            }
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }

    /// The value of the written type path `parts` up to `upto`
    /// (`Geo.Point`).
    fn qualified_type(&self, ctx: &Ctx<'_>, parts: &[Node<'_>], upto: Node<'_>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        let mut route = Vec::new();
        let mut val = self.name_at(ctx, parts[0], text(parts[0], source), &mut route)?;
        for part in &parts[1..] {
            if part.start_byte() > upto.start_byte() {
                break;
            }
            val = self.select(ctx, val, text(*part, source))?;
        }
        Ok(val)
    }

    /// The type an initializer call (`Point(x: 1)`) constructs.
    fn value_type(&self, ctx: &Ctx<'_>, value: Node<'_>) -> Res<TypeRef> {
        if value.kind() != "call_expression" {
            return Err(Limit::UnwrittenReceiverType);
        }
        let callee = value.named_child(0).ok_or(Limit::UnwrittenReceiverType)?;
        match self.expr(ctx, callee, &mut Vec::new())? {
            Val::Type(ty) if self.types(ty).kind != TypeKind::Protocol => Ok(ty),
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }

    fn expr(&self, ctx: &Ctx<'_>, node: Node<'_>, route: &mut Vec<RouteStep>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        match node.kind() {
            "simple_identifier" => self.name_at(ctx, node, text(node, source), route),
            "navigation_expression" => {
                let mut cursor = node.walk();
                let targets: Vec<Node<'_>> = node.children_by_field_name("target", &mut cursor).collect();
                let suffix = node
                    .child_by_field_name("suffix")
                    .and_then(|suffix| suffix.child_by_field_name("suffix"))
                    .ok_or(Limit::UnsupportedForm)?;
                let [target] = targets.as_slice() else { return Err(Limit::UnwrittenReceiverType) };
                let head = self.expr(ctx, *target, route)?;
                self.select(ctx, head, text(suffix, source))
            }
            "self_expression" => self.self_value(ctx, node),
            "call_expression" => Ok(Val::Value(self.value_type(ctx, node))),
            _ => Ok(Val::Value(Err(Limit::UnwrittenReceiverType))),
        }
    }

    /// `self` inside a type's own declaration: an instance, or the type in a
    /// `static`/`class` member.
    fn self_value(&self, ctx: &Ctx<'_>, node: Node<'_>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        let module = ctx.module.ok_or(Limit::ModuleNotInTree)?;
        let mut on_type = false;
        let mut current = node;
        while let Some(parent) = current.parent() {
            if parent.kind() == "function_declaration" && !on_type {
                on_type = is_static(parent, source);
            }
            if parent.kind() == "class_declaration" {
                let kind = parent.child_by_field_name("declaration_kind").map(|kind| text(kind, source));
                if kind == Some("extension") {
                    return Err(Limit::UnsupportedForm);
                }
                let name = parent.child_by_field_name("name").map(|name| text(name, source)).ok_or(Limit::UnsupportedForm)?;
                let decls = self.module_decls(module, name, Some(ctx.path), true);
                let Some(Val::Type(ty)) = self.single(&decls)? else { return Err(Limit::UnsupportedForm) };
                return Ok(if on_type { Val::Type(ty) } else { Val::Value(Ok(ty)) });
            }
            current = parent;
        }
        Err(Limit::UnsupportedForm)
    }

    /// `head.name`.
    fn select(&self, ctx: &Ctx<'_>, head: Val, name: &str) -> Res<Val> {
        match head {
            Val::Module(module) if Some(module.as_str()) == ctx.module => {
                Ok(self.single(&self.module_decls(&module, name, Some(ctx.path), true))?.unwrap_or(Val::External))
            }
            Val::Module(module) => {
                let found = self.exported(&module, name, false, 0)?;
                match found.as_slice() {
                    [] => Ok(Val::External),
                    [(val, _)] => Ok(val.clone()),
                    _ => Err(Limit::AmbiguousBinding),
                }
            }
            Val::Type(ty) => self.member(ty, name, true),
            Val::Value(typed) => self.member(typed?, name, false),
            Val::Decl { .. } => Err(Limit::UnwrittenReceiverType),
            Val::External => Ok(Val::External),
        }
    }

    fn evaluate(&self, ctx: &Ctx<'_>, node: Node<'_>, route: &mut Vec<RouteStep>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        let name = text(node, source);
        let Some(parent) = node.parent() else { return Err(Limit::UnsupportedForm) };
        match parent.kind() {
            "navigation_suffix" => {
                let navigation = parent.parent().ok_or(Limit::UnsupportedForm)?;
                self.expr(ctx, navigation, route)
            }
            "user_type" => {
                let mut cursor = parent.walk();
                let parts: Vec<Node<'_>> = parent.named_children(&mut cursor).filter(|part| part.kind() == "type_identifier").collect();
                if parts.first() == Some(&node) {
                    return self.name_at(ctx, node, name, route);
                }
                self.qualified_type(ctx, &parts, node)
            }
            "identifier" if parent.parent().is_some_and(|statement| statement.kind() == "import_declaration") => Ok(Val::External),
            "value_argument_label" => Ok(Val::External),
            _ => self.name_at(ctx, node, name, route),
        }
    }
}

/// Whether a function is a `static` or `class` member.
fn is_static(function: Node<'_>, source: &str) -> bool {
    let mut cursor = function.walk();
    function.children(&mut cursor).any(|child| {
        child.kind() == "class" || child.kind() == "modifiers" && text(child, source).split_whitespace().any(|word| word == "static")
    })
}

impl PackageResolver for SwiftResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let Some(syntax) = self.site_syntax(site) else { return Lookup::Limited(Limit::UnsupportedForm) };
        let module = if self.layout { module_of(&self.root, site.path) } else { None };
        let ctx = Ctx { path: site.path, syntax: &syntax, module: module.as_deref() };
        let (start, end) = (occurrence.span.start_byte as usize, occurrence.span.end_byte as usize);
        let Some(node) = syntax.tree.root_node().descendant_for_byte_range(start, end) else {
            return Lookup::Limited(Limit::UnsupportedForm);
        };
        if text(node, &syntax.text) != occurrence.target.name {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        let mut route = Vec::new();
        let found = self.evaluate(&ctx, node, &mut route).and_then(|val| match val {
            Val::Decl { file, name_start } => self.target(file, name_start).map(Some),
            Val::Type(ty) => self.target(ty.file, self.types(ty).name_start).map(Some),
            _ => Ok(None),
        });
        match found {
            Ok(Some(target)) => Lookup::Unique { target, route },
            Ok(None) => Lookup::Missing,
            Err(limit) => Lookup::Limited(limit),
        }
    }
}
