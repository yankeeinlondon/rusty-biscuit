//! The Go package resolver: packages from directories and package clauses,
//! import paths from `go.mod`'s module path, and name, selector and member
//! lookups over them.
//!
//! A package is the files of one directory that share a package clause; a
//! use sees its own package's top-level declarations (a test file also sees
//! the package's other test files) and the packages its file imports. An
//! import path names a package of the scope only through the `go.mod`
//! module path; without a `go.mod` only same-directory lookups are proven.
//! An import path a `go.mod` or `go.work` `replace` covers is limited, and an
//! invalid `go.mod` or `go.work` disables the resolver.
//! A file with a build constraint or a `_GOOS`/`_GOARCH` suffix holds
//! alternatives, so a declaration found there is conditional. Members are
//! found only from a written concrete type: a parameter's or `var`'s type,
//! or a composite literal. User contract: `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rayon::prelude::*;
use sniff::filesystem::repo::go::{GoModError, GoModManifest, parse_go_mod, parse_go_work};
use tree_sitter::Node;

use facts::{ImportName, Local, Shape, Syntax, TopKind, local_binding, node_at, text};

use super::config::{ConfigLimit, GO_WORK};
use super::resolver::{
    DisabledResolver, Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target,
    UseSite,
};
use crate::package::manifest::SourceLocation;
use crate::shared::{Occurrence, ReexportEntry, ReexportForm, SymbolScope};

use ResolutionLimit as Limit;

type Res<T> = Result<T, Limit>;

/// A package: its directory and package clause name.
type PkgKey = (PathBuf, String);

const GOOS: &[&str] = &[
    "aix", "android", "darwin", "dragonfly", "freebsd", "hurd", "illumos", "ios", "js", "linux", "nacl", "netbsd", "openbsd",
    "plan9", "solaris", "wasip1", "windows", "zos",
];
const GOARCH: &[&str] = &[
    "386", "amd64", "amd64p32", "arm", "armbe", "arm64", "arm64be", "loong64", "mips", "mipsle", "mips64", "mips64le",
    "mips64p32", "mips64p32le", "ppc", "ppc64", "ppc64le", "riscv", "riscv64", "s390", "s390x", "sparc", "sparc64", "wasm",
];

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    let go_name = |path: &Path| path.file_name().is_some_and(|name| name == "go.mod" || name == GO_WORK);
    if let Some(limit) = cx.config.unreadable.iter().find(|limit| go_name(&limit.path)) {
        return Box::new(DisabledResolver { limits: vec![limit.clone()] });
    }
    let module = match cx.config.get("go.mod").map(|file| (file, parse_go_mod(&file.bytes))) {
        None => None,
        Some((_, Ok(manifest))) => Some(manifest),
        Some((file, Err(error))) => return Box::new(DisabledResolver { limits: vec![document_limit(&file.path, &error)] }),
    };
    // A workspace's `replace` redirects every module of it; its `use` list
    // cannot redirect a proven route, since a second module providing a
    // package this module holds is an ambiguous import, a build error.
    let workspace = match cx.config.get(GO_WORK).map(|file| (file, parse_go_work(&file.bytes))) {
        None => Vec::new(),
        Some((file, Ok(work))) => work.replaced.into_iter().map(|replaced| (file.path.clone(), replaced)).collect(),
        Some((file, Err(error))) => return Box::new(DisabledResolver { limits: vec![document_limit(&file.path, &error)] }),
    };
    let limits = workspace
        .iter()
        .map(|(path, replaced)| ConfigLimit {
            path: path.clone(),
            pointer: "replace".to_string(),
            location: Some(SourceLocation { line: replaced.line, column: replaced.column }),
            reason: format!("replaces `{}` for the workspace, a redirection that is not supported", replaced.path),
        })
        .collect();
    let replaced = module
        .iter()
        .flat_map(|module| &module.replaced)
        .chain(workspace.iter().map(|(_, replaced)| replaced))
        .map(|replaced| replaced.path.clone())
        .collect();
    let files: Vec<GoFile> = cx
        .files
        .par_iter()
        .map(|input| {
            let records = input
                .index
                .symbols
                .iter()
                .filter(|record| record.scope != SymbolScope::Local)
                .filter_map(|record| Some((record.source.name_span.as_ref()?.start_byte, record.identity.qualified_name.clone())))
                .collect();
            let reexports = input.index.reexports.as_ref().map(|report| report.entries.clone()).unwrap_or_default();
            let name = input.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let ignored = name.starts_with('_')
                || name.starts_with('.')
                || !name.ends_with(".go")
                || input.path.components().any(|part| matches!(part.as_os_str().to_str(), Some("testdata" | "vendor")));
            let syntax = facts::parse(input.source.source()).map(Arc::new);
            let constrained = syntax.as_ref().is_some_and(|syntax| syntax.facts.build_constraint);
            GoFile {
                path: input.path.to_path_buf(),
                hash: input.source.hash().to_string(),
                test: name.ends_with("_test.go"),
                conditional: constrained || platform_suffix(&name),
                ignored,
                syntax,
                records,
                reexports,
            }
        })
        .collect();
    let mut packages: HashMap<PkgKey, Vec<usize>> = HashMap::new();
    for (at, file) in files.iter().enumerate() {
        if file.ignored {
            continue;
        }
        let (Some(dir), Some(syntax)) = (file.path.parent(), &file.syntax) else { continue };
        if let Some((clause, _)) = &syntax.facts.package {
            packages.entry((dir.to_path_buf(), clause.clone())).or_default().push(at);
        }
    }
    Box::new(GoResolver {
        root: cx.scope.root.clone(),
        module,
        replaced,
        limits,
        by_path: files.iter().enumerate().map(|(at, file)| (file.path.clone(), at)).collect(),
        files,
        packages,
        sites: Mutex::new(HashMap::new()),
    })
}

/// The limit of a `go.mod` or `go.work` that [`parse_go_mod`] or
/// [`parse_go_work`] rejected: it disables the resolver.
fn document_limit(path: &Path, error: &GoModError) -> ConfigLimit {
    ConfigLimit {
        path: path.to_path_buf(),
        pointer: error.directive.clone().unwrap_or_default(),
        location: error.location.map(|(line, column)| SourceLocation { line, column }),
        reason: error.to_string(),
    }
}

/// Whether a file name carries a `_GOOS`, `_GOARCH` or `_GOOS_GOARCH`
/// suffix (after removing `_test`), which `go build` treats as a constraint.
fn platform_suffix(name: &str) -> bool {
    let stem = name.strip_suffix(".go").unwrap_or(name);
    let stem = stem.strip_suffix("_test").unwrap_or(stem);
    let parts: Vec<&str> = stem.split('_').collect();
    let Some((last, rest)) = parts.split_last() else { return false };
    if rest.is_empty() {
        return false;
    }
    GOOS.contains(last) || GOARCH.contains(last)
}

struct GoFile {
    path: PathBuf,
    hash: String,
    test: bool,
    /// Under a build constraint or a platform suffix.
    conditional: bool,
    /// Never part of a package (`_`/`.` names, `testdata`, `vendor`).
    ignored: bool,
    syntax: Option<Arc<Syntax>>,
    /// Item and member records by name-token start: in-file qualified names.
    records: HashMap<u32, String>,
    reexports: Vec<ReexportEntry>,
}

struct GoResolver {
    root: PathBuf,
    module: Option<GoModManifest>,
    /// The module paths `go.mod`'s and the workspace's `replace` directives
    /// redirect.
    replaced: Vec<String>,
    /// The workspace `replace` directives, each a located limit.
    limits: Vec<ConfigLimit>,
    files: Vec<GoFile>,
    by_path: HashMap<PathBuf, usize>,
    packages: HashMap<PkgKey, Vec<usize>>,
    /// Use-site syntax by source hash (a base-mode site is not an input).
    sites: Mutex<HashMap<String, Option<Arc<Syntax>>>>,
}

/// Where a declaration is: an input file and its name-token start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DeclRef {
    file: usize,
    name_start: u32,
    kind: TopKind,
}

/// A package type declaration a value has.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TypeRef {
    file: usize,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Val {
    Decl(DeclRef),
    /// A member (field or method) of a package type.
    Member { file: usize, name_start: u32 },
    Package(PkgKey),
    /// Outside the package: the universe block, the standard library.
    External,
    /// A value whose type is that package type, or unknown for the reason.
    Value(Res<TypeRef>),
}

/// Where an expression is evaluated: a file's syntax and its package.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    path: &'a Path,
    syntax: &'a Syntax,
    /// The input this file is, for same-file targets.
    file: Option<usize>,
    test: bool,
}

/// What an import path names.
enum ImportTarget {
    Std,
    Package(PathBuf),
    Limited(Limit),
}

impl GoResolver {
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

    fn ctx<'a>(&'a self, path: &'a Path, syntax: &'a Syntax) -> Ctx<'a> {
        let test = path.file_name().is_some_and(|name| name.to_string_lossy().ends_with("_test.go"));
        let file = self.by_path.get(path).copied();
        Ctx { path, syntax, file, test }
    }

    fn input_ctx(&self, file: usize) -> Option<Ctx<'_>> {
        let entry = &self.files[file];
        entry.syntax.as_deref().map(|syntax| Ctx { path: &entry.path, syntax, file: Some(file), test: entry.test })
    }

    fn package_of(&self, ctx: &Ctx<'_>) -> Res<PkgKey> {
        let clause = ctx.syntax.facts.package.as_ref().ok_or(Limit::ModuleNotInTree)?;
        let dir = ctx.path.parent().ok_or(Limit::ModuleNotInTree)?;
        Ok((dir.to_path_buf(), clause.0.clone()))
    }

    fn target(&self, file: usize, name_start: u32) -> Res<Target> {
        let entry = &self.files[file];
        let qualified = entry.records.get(&name_start).ok_or(Limit::UnsupportedForm)?;
        Ok(Target { path: entry.path.clone(), qualified_name: qualified.clone() })
    }

    fn classify(&self, path: &str) -> ImportTarget {
        let replaced = self.replaced.iter().any(|replaced| {
            path == replaced || path.strip_prefix(replaced.as_str()).is_some_and(|rest| rest.starts_with('/'))
        });
        if replaced {
            return ImportTarget::Limited(Limit::UnsupportedConfig);
        }
        if let Some(module) = &self.module {
            if path == module.module {
                return ImportTarget::Package(self.root.clone());
            }
            if let Some(rest) = path.strip_prefix(module.module.as_str()).and_then(|rest| rest.strip_prefix('/')) {
                return ImportTarget::Package(rest.split('/').fold(self.root.clone(), |dir, part| dir.join(part)));
            }
        }
        // The standard library's paths have no dot in their first element.
        if !path.split('/').next().unwrap_or_default().contains('.') {
            return ImportTarget::Std;
        }
        if self.module.is_none() {
            return ImportTarget::Limited(Limit::ModuleNotInTree);
        }
        // Another module, or one a `go.work` or the module cache supplies.
        ImportTarget::Limited(Limit::OutsideScope)
    }

    /// The importable package of a directory: its non-test files' clause.
    fn dir_package(&self, dir: &Path) -> Res<PkgKey> {
        let names: BTreeSet<&str> = self
            .packages
            .iter()
            .filter(|((at, _), files)| at == dir && files.iter().any(|&file| !self.files[file].test))
            .map(|((_, name), _)| name.as_str())
            .collect();
        match names.into_iter().collect::<Vec<_>>().as_slice() {
            [one] => Ok((dir.to_path_buf(), (*one).to_string())),
            [] => Err(Limit::ModuleNotInTree),
            _ => Err(Limit::AmbiguousModuleRoute),
        }
    }

    /// The name an import binds in its file, `None` for a dot or blank
    /// import, or the reason it is unknown.
    fn import_binding(&self, name: &ImportName, path: &str) -> Res<Option<String>> {
        match name {
            ImportName::Alias(alias) => Ok(Some(alias.clone())),
            ImportName::Dot | ImportName::Blank => Ok(None),
            ImportName::Default => match self.classify(path) {
                ImportTarget::Std => {
                    let mut parts: Vec<&str> = path.split('/').collect();
                    let last = parts.pop().unwrap_or_default();
                    let versioned = last.len() > 1 && last.starts_with('v') && last[1..].chars().all(|c| c.is_ascii_digit());
                    Ok(Some(if versioned { parts.pop().unwrap_or(last) } else { last }.to_string()))
                }
                ImportTarget::Package(dir) => self.dir_package(&dir).map(|(_, name)| Some(name)),
                ImportTarget::Limited(limit) => Err(limit),
            },
        }
    }

    /// The declarations named `name` in `pkg` visible from a test file
    /// (`test`) or not.
    fn package_decl(&self, pkg: &PkgKey, name: &str, test: bool) -> Res<Option<DeclRef>> {
        let mut found: Vec<(DeclRef, bool)> = Vec::new();
        for &file in self.packages.get(pkg).map(Vec::as_slice).unwrap_or_default() {
            let entry = &self.files[file];
            if entry.test && !test {
                continue;
            }
            let Some(syntax) = &entry.syntax else { continue };
            for top in syntax.facts.top.iter().filter(|top| top.name == name && name != "_" && !(top.kind == TopKind::Func && name == "init")) {
                found.push((DeclRef { file, name_start: top.name_start, kind: top.kind }, entry.conditional));
            }
        }
        match found.as_slice() {
            [] => Ok(None),
            _ if found.iter().any(|(_, conditional)| *conditional) => Err(Limit::ConditionalDeclaration),
            [(one, _)] => Ok(Some(*one)),
            _ => Err(Limit::AmbiguousBinding),
        }
    }

    /// The lookup of an unqualified name at `node`: function scopes, the
    /// file's imports, the package, then the universe.
    fn ident(&self, ctx: &Ctx<'_>, node: Node<'_>, name: &str, route: &mut Vec<RouteStep>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        if let Some(local) = local_binding(node, name, source) {
            return Ok(Val::Value(self.local_type(ctx, local)));
        }
        let mut unknown: Option<Limit> = None;
        let mut matched = Vec::new();
        for import in &ctx.syntax.facts.imports {
            match self.import_binding(&import.name, &import.path) {
                Ok(Some(bound)) if bound == name => matched.push(import),
                Ok(_) => {}
                Err(limit) => unknown = unknown.or(Some(limit)),
            }
        }
        match matched.as_slice() {
            [] => {}
            [import] => {
                route.push(RouteStep { kind: RouteKind::Import, path: ctx.path.to_path_buf(), span: import.spec.clone() });
                return match self.classify(&import.path) {
                    ImportTarget::Std => Ok(Val::External),
                    ImportTarget::Package(dir) => self.dir_package(&dir).map(Val::Package),
                    ImportTarget::Limited(limit) => Err(limit),
                };
            }
            _ => return Err(Limit::AmbiguousBinding),
        }
        let pkg = self.package_of(ctx)?;
        if let Some(decl) = self.package_decl(&pkg, name, ctx.test)? {
            if Some(decl.file) != ctx.file
                && let Some((_, clause)) = self.files[decl.file].syntax.as_ref().and_then(|syntax| syntax.facts.package.as_ref())
            {
                route.push(RouteStep { kind: RouteKind::Module, path: self.files[decl.file].path.clone(), span: clause.clone() });
            }
            return Ok(Val::Decl(decl));
        }
        if let Some(limit) = unknown {
            return Err(limit);
        }
        if ctx.syntax.facts.imports.iter().any(|import| import.name == ImportName::Dot) {
            return Err(Limit::UnsupportedForm);
        }
        Ok(Val::External)
    }

    fn local_type(&self, ctx: &Ctx<'_>, local: Local<'_>) -> Res<TypeRef> {
        match local {
            Local::Typed(written) => self.resolve_type(ctx, written, 0),
            Local::Value(value) => self.literal_type(ctx, value),
            Local::Opaque => Err(Limit::UnwrittenReceiverType),
        }
    }

    /// The type a composite literal (or `&` of one) writes.
    fn literal_type(&self, ctx: &Ctx<'_>, value: Node<'_>) -> Res<TypeRef> {
        match value.kind() {
            "composite_literal" => {
                let written = value.child_by_field_name("type").ok_or(Limit::UnwrittenReceiverType)?;
                self.resolve_type(ctx, written, 0)
            }
            "unary_expression" if value.child_by_field_name("operator").is_some_and(|op| text(op, &ctx.syntax.text) == "&") => {
                self.literal_type(ctx, value.child_by_field_name("operand").ok_or(Limit::UnwrittenReceiverType)?)
            }
            "parenthesized_expression" => self.literal_type(ctx, value.named_child(0).ok_or(Limit::UnwrittenReceiverType)?),
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }

    /// The package type a written type names, through pointers, generic
    /// instantiations and aliases.
    fn resolve_type(&self, ctx: &Ctx<'_>, written: Node<'_>, depth: usize) -> Res<TypeRef> {
        if depth > 16 {
            return Err(Limit::UnsupportedForm);
        }
        let source = ctx.syntax.text.as_str();
        let val = match written.kind() {
            "pointer_type" | "parenthesized_type" => {
                return self.resolve_type(ctx, written.named_child(0).ok_or(Limit::UnwrittenReceiverType)?, depth);
            }
            "generic_type" => {
                return self.resolve_type(ctx, written.child_by_field_name("type").ok_or(Limit::UnwrittenReceiverType)?, depth);
            }
            "type_identifier" => self.ident(ctx, written, text(written, source), &mut Vec::new())?,
            "qualified_type" => {
                let (Some(package), Some(name)) = (written.child_by_field_name("package"), written.child_by_field_name("name"))
                else {
                    return Err(Limit::UnwrittenReceiverType);
                };
                self.qualified(ctx, package, text(name, source), &mut Vec::new())?
            }
            _ => return Err(Limit::UnwrittenReceiverType),
        };
        match val {
            Val::Decl(decl) => self.type_of_decl(decl, depth),
            Val::External => Err(Limit::UnwrittenReceiverType),
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }

    fn type_of_decl(&self, decl: DeclRef, depth: usize) -> Res<TypeRef> {
        let ctx = self.input_ctx(decl.file).ok_or(Limit::UnsupportedForm)?;
        let top = ctx.syntax.facts.top.iter().find(|top| top.name_start == decl.name_start).ok_or(Limit::UnsupportedForm)?;
        match decl.kind {
            TopKind::Type => Ok(TypeRef { file: decl.file, name: top.name.clone() }),
            TopKind::Alias => {
                let range = top.type_range.ok_or(Limit::UnsupportedForm)?;
                let written = node_at(&ctx.syntax.tree, range).ok_or(Limit::UnsupportedForm)?;
                self.resolve_type(&ctx, written, depth + 1)
            }
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }

    /// `package.name` where `package` is the identifier written before the
    /// dot: an import's exported declaration.
    fn qualified(&self, ctx: &Ctx<'_>, package: Node<'_>, name: &str, route: &mut Vec<RouteStep>) -> Res<Val> {
        let head = self.ident(ctx, package, text(package, &ctx.syntax.text), route)?;
        self.select(head, name, route)
    }

    /// `value.name` for an evaluated operand.
    fn select(&self, operand: Val, name: &str, route: &mut Vec<RouteStep>) -> Res<Val> {
        match operand {
            Val::Package(pkg) => {
                if !exported(name) {
                    return Ok(Val::External);
                }
                match self.package_decl(&pkg, name, false)? {
                    Some(decl) => self.follow_alias(decl, route),
                    None => Ok(Val::External),
                }
            }
            Val::External => Ok(Val::External),
            Val::Value(typed) => self.member(&typed?, name),
            Val::Decl(decl) if decl.kind == TopKind::Var => {
                let ctx = self.input_ctx(decl.file).ok_or(Limit::UnsupportedForm)?;
                let top = ctx.syntax.facts.top.iter().find(|top| top.name_start == decl.name_start);
                let range = top.and_then(|top| top.type_range).ok_or(Limit::UnwrittenReceiverType)?;
                let written = node_at(&ctx.syntax.tree, range).ok_or(Limit::UnsupportedForm)?;
                self.member(&self.resolve_type(&ctx, written, 0)?, name)
            }
            // A method expression (`T.M`) or a selector of a function value.
            Val::Decl(_) => Err(Limit::UnsupportedForm),
            Val::Member { .. } => Err(Limit::UnwrittenReceiverType),
        }
    }

    /// An exported alias whose re-export evidence is definite is followed to
    /// the declaration it names (an alias preserves identity); any other
    /// declaration is itself.
    fn follow_alias(&self, decl: DeclRef, route: &mut Vec<RouteStep>) -> Res<Val> {
        if decl.kind != TopKind::Alias {
            return Ok(Val::Decl(decl));
        }
        let entry = &self.files[decl.file];
        let ctx = self.input_ctx(decl.file).ok_or(Limit::UnsupportedForm)?;
        let top = ctx.syntax.facts.top.iter().find(|top| top.name_start == decl.name_start).ok_or(Limit::UnsupportedForm)?;
        let Some(forward) = entry.reexports.iter().find(|forward| {
            forward.form == ReexportForm::Named && forward.scope.is_none() && forward.exported_name.as_deref() == Some(top.name.as_str())
        }) else {
            return Ok(Val::Decl(decl));
        };
        if forward.conditional || entry.conditional {
            return Err(Limit::ConditionalDeclaration);
        }
        let range = top.type_range.ok_or(Limit::UnsupportedForm)?;
        let written = node_at(&ctx.syntax.tree, range).ok_or(Limit::UnsupportedForm)?;
        let (Some(package), Some(name)) = (written.child_by_field_name("package"), written.child_by_field_name("name")) else {
            return Ok(Val::Decl(decl));
        };
        let mut steps = vec![RouteStep { kind: RouteKind::Reexport, path: entry.path.clone(), span: forward.statement_span.clone() }];
        let found = self.qualified(&ctx, package, text(name, &ctx.syntax.text), &mut Vec::new())?;
        match found {
            Val::Decl(target) => {
                route.append(&mut steps);
                Ok(Val::Decl(target))
            }
            Val::External => Err(Limit::OutsideScope),
            _ => Err(Limit::UnsupportedForm),
        }
    }

    /// The field or method `name` of the package type `ty`.
    fn member(&self, ty: &TypeRef, name: &str) -> Res<Val> {
        let entry = &self.files[ty.file];
        let syntax = entry.syntax.as_ref().ok_or(Limit::UnsupportedForm)?;
        let shape = syntax.facts.shapes.get(&ty.name).cloned().unwrap_or_default();
        let ctx = self.input_ctx(ty.file).ok_or(Limit::UnsupportedForm)?;
        let pkg = self.package_of(&ctx)?;
        let mut found: Vec<(usize, u32, bool)> = Vec::new();
        if let Shape::Struct { fields, .. } = &shape {
            found.extend(fields.iter().filter(|(field, _)| field == name).map(|(_, start)| (ty.file, *start, entry.conditional)));
        }
        for &file in self.packages.get(&pkg).map(Vec::as_slice).unwrap_or_default() {
            let other = &self.files[file];
            let Some(syntax) = &other.syntax else { continue };
            found.extend(
                syntax
                    .facts
                    .methods
                    .iter()
                    .filter(|method| method.receiver == ty.name && method.name == name)
                    .map(|method| (file, method.name_start, other.conditional || other.test)),
            );
        }
        match (found.as_slice(), &shape) {
            (_, Shape::Interface) => Err(Limit::MultipleMemberCandidates),
            ([], Shape::Struct { embedded: true, .. }) => Err(Limit::UnsupportedForm),
            ([], Shape::Struct { .. }) => Ok(Val::External),
            ([], Shape::Other) => Err(Limit::UnsupportedForm),
            _ if found.iter().any(|(_, _, conditional)| *conditional) => Err(Limit::ConditionalDeclaration),
            ([(file, name_start, _)], _) => Ok(Val::Member { file: *file, name_start: *name_start }),
            _ => Err(Limit::MultipleMemberCandidates),
        }
    }

    /// The value of an operand expression of a selector.
    fn operand(&self, ctx: &Ctx<'_>, node: Node<'_>, route: &mut Vec<RouteStep>) -> Res<Val> {
        match node.kind() {
            "identifier" => self.ident(ctx, node, text(node, &ctx.syntax.text), route),
            "composite_literal" | "unary_expression" => Ok(Val::Value(self.literal_type(ctx, node))),
            "parenthesized_expression" => self.operand(ctx, node.named_child(0).ok_or(Limit::UnwrittenReceiverType)?, route),
            _ => Ok(Val::Value(Err(Limit::UnwrittenReceiverType))),
        }
    }

    /// The value the name token `node` refers to, read as a field use
    /// when `field`: a named literal type's key is both a field-use and a
    /// value occurrence, and the literal's type decides which one it is.
    fn evaluate(&self, ctx: &Ctx<'_>, node: Node<'_>, field: bool, route: &mut Vec<RouteStep>) -> Res<Val> {
        let source = ctx.syntax.text.as_str();
        let name = text(node, source);
        let Some(parent) = node.parent() else { return Err(Limit::UnsupportedForm) };
        match parent.kind() {
            "selector_expression" if parent.child_by_field_name("field") == Some(node) => {
                let operand = parent.child_by_field_name("operand").ok_or(Limit::UnsupportedForm)?;
                let head = self.operand(ctx, operand, route)?;
                self.select(head, name, route)
            }
            "qualified_type" if parent.child_by_field_name("name") == Some(node) => {
                let package = parent.child_by_field_name("package").ok_or(Limit::UnsupportedForm)?;
                self.qualified(ctx, package, name, route)
            }
            "import_spec" | "package_clause" => Ok(Val::External),
            "literal_element" if is_struct_key(parent) => {
                let literal = parent.parent().and_then(|keyed| keyed.parent()).and_then(|value| value.parent());
                match literal.filter(|literal| literal.kind() == "composite_literal") {
                    Some(literal) => {
                        let ty = self.literal_type(ctx, literal)?;
                        let shape = self.files[ty.file].syntax.as_ref().and_then(|syntax| syntax.facts.shapes.get(&ty.name));
                        match (shape, field) {
                            (Some(Shape::Struct { .. }), true) => self.member(&ty, name),
                            (_, false) if !matches!(shape, Some(Shape::Struct { .. })) => self.ident(ctx, node, name, route),
                            _ => Ok(Val::External),
                        }
                    }
                    None => Err(Limit::UnwrittenReceiverType),
                }
            }
            _ => self.ident(ctx, node, name, route),
        }
    }

    fn lookup(&self, ctx: &Ctx<'_>, node: Node<'_>, field: bool) -> Lookup {
        let mut route = Vec::new();
        let found = self.evaluate(ctx, node, field, &mut route).and_then(|val| match val {
            Val::Decl(decl) => self.target(decl.file, decl.name_start).map(Some),
            Val::Member { file, name_start } => self.target(file, name_start).map(Some),
            _ => Ok(None),
        });
        match found {
            Ok(Some(target)) => Lookup::Unique { target, route },
            Ok(None) => Lookup::Missing,
            Err(limit) => Lookup::Limited(limit),
        }
    }
}

/// Whether a literal element is the key of a keyed element.
fn is_struct_key(element: Node<'_>) -> bool {
    element.parent().is_some_and(|keyed| keyed.kind() == "keyed_element" && keyed.child_by_field_name("key") == Some(element))
}

fn exported(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}

impl PackageResolver for GoResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let Some(syntax) = self.site_syntax(site) else { return Lookup::Limited(Limit::UnsupportedForm) };
        let ctx = self.ctx(site.path, &syntax);
        let (start, end) = (occurrence.span.start_byte as usize, occurrence.span.end_byte as usize);
        let Some(node) = syntax.tree.root_node().descendant_for_byte_range(start, end) else {
            return Lookup::Limited(Limit::UnsupportedForm);
        };
        if text(node, &syntax.text) != occurrence.target.name {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        self.lookup(&ctx, node, occurrence.field_use.is_some())
    }

    fn exposed_names(&self, target: &Target) -> Vec<String> {
        let mut names = BTreeSet::new();
        for (file, entry) in self.files.iter().enumerate() {
            let Some(syntax) = &entry.syntax else { continue };
            for top in syntax.facts.top.iter().filter(|top| top.kind == TopKind::Alias) {
                let decl = DeclRef { file, name_start: top.name_start, kind: top.kind };
                if let Ok(Val::Decl(found)) = self.follow_alias(decl, &mut Vec::new())
                    && found != decl
                    && self.target(found.file, found.name_start).as_ref() == Ok(target)
                {
                    names.insert(top.name.clone());
                }
            }
        }
        names.into_iter().collect()
    }

    fn config_limits(&self) -> Vec<ConfigLimit> {
        self.limits.clone()
    }
}
