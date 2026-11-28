//! The contract between the dependent search and the per-language package
//! resolvers.
//!
//! A resolver is built once per search and side (current, or a base package
//! rebuilt from its pinned tree) from every captured source of its language
//! family and the scope's [`PackageConfig`]. It answers one question per
//! written reference: which declaration of the package, if any, the
//! reference binds to. The answer is [`Lookup::Unique`] only when the
//! language's rules prove one binding; anything it cannot prove is
//! [`Lookup::Limited`] with a stable reason, never a guess.
//!
//! Resolvers own everything they derive (module graphs, binding tables,
//! package-only syntax facts); nothing they compute is persisted. User
//! contract: `tree-hugger/docs/blast-radius.md`.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::config::{ConfigLimit, PackageConfig};
use super::inventory::PackageScope;
use crate::file::source_file::SourceFile;
use crate::shared::{FileSymbolIndex, Occurrence, ProgrammingLanguage, SymbolRecord, SymbolRef, TextSpan};

/// The languages that share one resolver: a TypeScript file can import a
/// JavaScript one, a C++ file includes C headers, and a Bash script can
/// source a Zsh one, so each pair is one family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum ResolverFamily {
    Rust,
    Ecma,
    Python,
    Go,
    Swift,
    Scala,
    Native,
    Java,
    CSharp,
    Php,
    Perl,
    Lua,
    Shell,
}

impl ResolverFamily {
    pub(crate) fn of(language: ProgrammingLanguage) -> Self {
        use ProgrammingLanguage as L;
        match language {
            L::Rust => Self::Rust,
            L::TypeScript | L::JavaScript => Self::Ecma,
            L::Python => Self::Python,
            L::Go => Self::Go,
            L::Swift => Self::Swift,
            L::Scala => Self::Scala,
            L::C | L::Cpp => Self::Native,
            L::Java => Self::Java,
            L::CSharp => Self::CSharp,
            L::Php => Self::Php,
            L::Perl => Self::Perl,
            L::Lua => Self::Lua,
            L::Bash | L::Zsh => Self::Shell,
        }
    }
}

/// One captured source a resolver is built from.
///
/// `index` holds the file's declarations (with containment and its import,
/// export and re-export records); its qualified names are **in-file** (no
/// path prefix). Occurrences may or may not be present.
pub(crate) struct ResolverInput<'a> {
    /// The file identity (current side) or the scope-joined base path.
    pub path: &'a Path,
    pub source: &'a SourceFile,
    pub index: &'a FileSymbolIndex,
}

/// Everything a resolver is built from.
pub(crate) struct ResolverContext<'a> {
    pub scope: &'a PackageScope,
    pub config: &'a PackageConfig,
    /// Every captured source of the family, in path order.
    pub files: &'a [ResolverInput<'a>],
}

/// A file whose references are being resolved.
///
/// For the current side this is one of the resolver's own inputs. When a
/// current use is traced through a base package (a removed declaration),
/// `source` and `index` are the **current** file while the resolver was built
/// from the base package: the file's own imports and written references come
/// from `source`, and its module position from the resolver's inputs at
/// `path`. A resolver must therefore derive per-file facts from `source`
/// (it may memoize them by [`SourceFile::hash`]), not from its inputs.
pub(crate) struct UseSite<'a> {
    pub path: &'a Path,
    pub source: &'a SourceFile,
    /// In-file qualified names; occurrences present.
    pub index: &'a FileSymbolIndex,
}

/// A declaration of the package: its file and in-file qualified name, as in
/// its record's `identity.qualified_name`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Target {
    pub path: PathBuf,
    pub qualified_name: String,
}

/// What a route step followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteKind {
    /// An import binding (`use`, `import`, `from … import`, `require`).
    Import,
    /// A named or aliased forwarding re-export.
    Reexport,
    /// A glob or wildcard import or re-export.
    Glob,
    /// A module declaration or written module path segment.
    Module,
}

/// One hop on the way from a written reference to its declaration: the
/// statement that was followed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteStep {
    pub kind: RouteKind,
    /// The file holding the statement.
    pub path: PathBuf,
    pub span: TextSpan,
}

/// Why a resolver could not prove a binding. Stable snake_case codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionLimit {
    /// More than one declaration or import binds the name (two globs, a
    /// glob and a conflicting route).
    AmbiguousBinding,
    /// The module a path names has several possible files, or the file is
    /// reachable as several modules that disagree.
    AmbiguousModuleRoute,
    /// The binding depends on a conditional declaration (`#[cfg]`, a
    /// conditional import or definition).
    ConditionalDeclaration,
    /// The file is not part of any module tree the resolver derived (no
    /// crate root reaches it, no package root contains it).
    ModuleNotInTree,
    /// The route leaves the package scope (another crate or package).
    OutsideScope,
    /// A dynamic or computed import (`import()`, `importlib`, a computed
    /// specifier, a shadowed loader).
    DynamicImport,
    /// A written form the resolver does not model.
    UnsupportedForm,
    /// Package configuration that limits resolution (malformed, unreadable
    /// or unmodeled); see the report's configuration limits.
    UnsupportedConfig,
    /// A member use whose receiver type is not written.
    UnwrittenReceiverType,
    /// Several members match a written type (trait impls, overloads).
    MultipleMemberCandidates,
    /// A scope rule the resolver does not model (`global`, `nonlocal`,
    /// dynamic class mutation, reassignment).
    UnmodeledScopeRule,
    /// A source of the language family could not be read or analyzed, or
    /// parsed only with recovery, so the package model may lack the binding
    /// (or a competing one), or the route passed through a recovered
    /// source. Set by the search, never by a resolver.
    IncompleteSources,
}

/// A resolver's answer for one written reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Lookup {
    /// The language's rules bind the reference to exactly this declaration.
    Unique { target: Target, route: Vec<RouteStep> },
    /// Every supported route was checked and none binds the reference to a
    /// declaration of the package (it names something outside it, such as a
    /// standard library item, or nothing).
    Missing,
    /// The binding could not be proven.
    Limited(ResolutionLimit),
}

/// A package resolver for one language family and side.
pub(crate) trait PackageResolver: Send + Sync {
    /// The binding of one file-local occurrence of `site`, a field-use
    /// occurrence included (proven from the receiver's written type).
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup;

    /// The binding of a declaration's written `extends`/`implements` target
    /// at the one clause whose terminal name is `target.source_span`: a
    /// record that writes the same spelling in several clauses (Rust's
    /// `impl Shape for Kid` in two modules) has each clause bound from its
    /// own position.
    fn resolve_relation(&self, _site: &UseSite<'_>, _record: &SymbolRecord, _target: &SymbolRef) -> Lookup {
        Lookup::Limited(ResolutionLimit::UnsupportedForm)
    }

    /// Where `record`'s relation to `target` is written when the language
    /// writes it apart from the declaration (Rust's `impl Tr for Q` for
    /// `struct Q` and for the impl's members): the byte range of the
    /// written base's terminal name in each such clause whose self type is
    /// the record itself, by declaration identity rather than by name.
    /// These add to the target's own `source_span`, which names one clause
    /// only when equal spellings in several clauses are listed once. `None`
    /// when the language writes the record's relations in its own header.
    fn relation_clauses(&self, _site: &UseSite<'_>, _record: &SymbolRecord, _target: &SymbolRef) -> Option<Vec<(u32, u32)>> {
        None
    }

    /// Other names `target` is reachable by in the package (a re-export
    /// alias: `export { add as plus }`), so uses spelled differently are
    /// still searched.
    fn exposed_names(&self, _target: &Target) -> Vec<String> {
        Vec::new()
    }

    /// The locals `site` binds to a module member outside its import
    /// records (`const { read: parse } = require('./api')`), as (local name,
    /// member's exported name, `None` for a member the file computes, which
    /// may be any). A use of one is looked up even when the file's own
    /// scoping binds it, and the member's name finds the alias.
    fn module_locals(&self, _site: &UseSite<'_>) -> Vec<(String, Option<String>)> {
        Vec::new()
    }

    /// Configuration that limited this resolver.
    fn config_limits(&self) -> Vec<ConfigLimit> {
        Vec::new()
    }

    /// Whether every lookup reports, through [`consult`], each source whose
    /// declarations or forwarding it read. Only then can the search judge an
    /// answer by the sources that decided it rather than by every source of
    /// the family; a resolver that memoizes answers across lookups, or binds
    /// through sets it does not enumerate, must leave this `false`.
    fn records_consulted(&self) -> bool {
        false
    }
}

/// `text` without its comments and whitespace: the path a written clause
/// spells (`Geo.Shape` for `Geo /* docs */ . Shape`). Block comments and
/// `//` line comments are the clause syntax of every language with type
/// relations; Python and PHP also write `#` line comments.
pub(crate) fn written_path(text: &str, hash_comments: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("/*") {
            rest = rest[2..].find("*/").map_or("", |end| &rest[2 + end + 2..]);
        } else if rest.starts_with("//") || (hash_comments && c == '#') {
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
        } else {
            if !c.is_whitespace() {
                out.push(c);
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

thread_local! {
    static CONSULTED: RefCell<Option<BTreeSet<PathBuf>>> = const { RefCell::new(None) };
}

/// Notes that the running lookup read what the package source at `path`
/// declares or forwards. A no-op outside [`consulting`].
pub(crate) fn consult(path: &Path) {
    CONSULTED.with(|consulted| {
        if let Some(set) = consulted.borrow_mut().as_mut()
            && !set.contains(path)
        {
            set.insert(path.to_path_buf());
        }
    });
}

/// `lookup`'s answer and the sources it [`consult`]ed. Lookups run on the
/// calling thread; a nested call's sources are also its caller's.
pub(crate) fn consulting<T>(lookup: impl FnOnce() -> T) -> (T, BTreeSet<PathBuf>) {
    let outer = CONSULTED.with(|consulted| consulted.borrow_mut().replace(BTreeSet::new()));
    let answer = lookup();
    let found = CONSULTED.with(|consulted| {
        let mut slot = consulted.borrow_mut();
        let found = slot.take().unwrap_or_default();
        *slot = outer.map(|mut outer| {
            outer.extend(found.iter().cloned());
            outer
        });
        found
    });
    (answer, found)
}

/// A resolver whose configuration could not be used: it proves nothing.
pub(crate) struct DisabledResolver {
    pub limits: Vec<ConfigLimit>,
}

impl PackageResolver for DisabledResolver {
    fn resolve(&self, _site: &UseSite<'_>, _occurrence: &Occurrence) -> Lookup {
        Lookup::Limited(ResolutionLimit::UnsupportedConfig)
    }

    fn resolve_relation(&self, _site: &UseSite<'_>, _record: &SymbolRecord, _target: &SymbolRef) -> Lookup {
        Lookup::Limited(ResolutionLimit::UnsupportedConfig)
    }

    fn config_limits(&self) -> Vec<ConfigLimit> {
        self.limits.clone()
    }
}

/// Builds the resolver of `family` over `cx`.
pub(crate) fn build(family: ResolverFamily, cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    match family {
        ResolverFamily::Rust => super::rust::build(cx),
        ResolverFamily::Ecma => super::ecma::build(cx),
        ResolverFamily::Python => super::python::build(cx),
        ResolverFamily::Go => super::go::build(cx),
        ResolverFamily::Swift => super::swift::build(cx),
        ResolverFamily::Scala => super::scala::build(cx),
        ResolverFamily::Native => super::c::build(cx),
        ResolverFamily::Java => super::java::build(cx),
        ResolverFamily::CSharp => super::csharp::build(cx),
        ResolverFamily::Php => super::php::build(cx),
        ResolverFamily::Perl => super::perl::build(cx),
        ResolverFamily::Lua => super::lua::build(cx),
        ResolverFamily::Shell => super::shell::build(cx),
    }
}
