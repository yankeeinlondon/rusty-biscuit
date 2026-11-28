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

    /// The binding of a declaration's written `extends`/`implements` target.
    fn resolve_relation(&self, _site: &UseSite<'_>, _record: &SymbolRecord, _target: &SymbolRef) -> Lookup {
        Lookup::Limited(ResolutionLimit::UnsupportedForm)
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
