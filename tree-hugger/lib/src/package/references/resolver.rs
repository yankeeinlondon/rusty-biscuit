//! The contract between the dependent search and the per-language package
//! resolvers.
//!
//! A resolver is built once per search and side (current, or a base package
//! rebuilt from its pinned tree) from every captured source of its language
//! family and the scope's [`PackageConfig`]. It answers one question per
//! written reference: which declaration of the package, if any, the
//! reference binds to. The answer is [`Lookup::Unique`] only when the
//! language's rules prove one binding; anything it cannot prove is
//! [`Lookup::Limited`] or [`Lookup::CompetingModuleTargets`] with a
//! stable limitation, never a guess.
//!
//! Resolvers own everything they derive (module graphs, binding tables,
//! package-only syntax facts); nothing they compute is persisted. User
//! contract: `tree-hugger/docs/blast-radius.md`.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::config::{ConfigLimit, PackageConfig};
use crate::blast_radius::{TestPlacement, UnplacedReason};
use super::inventory::{PackageInventory, PackageScope};
use crate::file::source_file::SourceFile;
use crate::shared::{FileSymbolIndex, Occurrence, ProgrammingLanguage, SymbolId, SymbolRecord, SymbolRef, TextSpan};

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
    pub inventory: &'a PackageInventory,
    /// Every analyzed source of the family, in path order.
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

/// A declaration of the package. A Rust impl member can share its display
/// name with other impls of the same nominal type.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Target {
    pub path: PathBuf,
    pub qualified_name: String,
    pub id: Option<String>,
}

impl Target {
    pub(crate) fn named(path: PathBuf, qualified_name: String) -> Self {
        Self { path, qualified_name, id: None }
    }

    pub(crate) fn names(&self, record: &SymbolRecord) -> bool {
        record.identity.qualified_name == self.qualified_name
            && self.id.as_ref().is_none_or(|id| id == &record.id.0)
    }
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
    /// Every authored module context binds to the same declaration. The
    /// search verifies all the routes before publishing a representative one.
    AgreedModuleTarget {
        target: Target,
        routes: Vec<Vec<RouteStep>>,
        context_files: BTreeSet<PathBuf>,
    },
    /// The module contexts disagree. Their known package targets are
    /// exhaustive, so other targets can be ruled out.
    CompetingModuleTargets(BTreeSet<Target>),
    /// Every supported route was checked and none binds the reference to a
    /// declaration.
    Missing,
    /// The written path leads outside the package. Its declaration is
    /// opaque, but its route cannot prove a package target or its absence.
    Outside,
    /// A local binding occupies the site and has no package target.
    Local,
    /// The binding could not be proven.
    Limited(ResolutionLimit),
}

/// One module placement in one test target. The numbers are the
/// resolver's own and mean nothing outside the resolver that issued them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PlacementKey {
    pub target: usize,
    pub module: usize,
}

/// A placement of a runnable test declaration; `key` is `Some` exactly for
/// a known module placement in a test target (placed or not).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TestPlacementFact {
    pub key: Option<PlacementKey>,
    pub placement: TestPlacement,
}

/// One placement of a runnable test, with what its attributes and the
/// modules around it say about running it there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListedTest {
    /// The test's file identity.
    pub path: PathBuf,
    pub id: SymbolId,
    pub placement: TestPlacement,
    /// The `cfg` predicates other than exactly `test` that this placement
    /// depends on, as written; several are joined as `all(…)`.
    pub condition: Option<String>,
    /// `#[ignore]`, conditional or not.
    pub ignored: bool,
    /// The function is not one test under its own name for certain: an
    /// `rstest` family, or an attribute macro that may rewrite it.
    pub expands: bool,
}

/// A use context the placement model does not cover: in `target` when the
/// route is known to be in that target, else anywhere in the package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct UnresolvedContext {
    pub target: Option<usize>,
    pub reason: UnplacedReason,
}

/// One proven step between placements: a use in `using` binds to the
/// declaration `target` in `endpoint`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PlacedEdge {
    pub using: PlacementKey,
    pub endpoint: PlacementKey,
    pub target: Target,
}

/// A lookup for a test search: the ordinary answer, unchanged, and the
/// per-placement evidence behind it. Every definite module context of the
/// site is resolved on its own, so contexts that disagree (which make the
/// ordinary answer limited) still contribute their edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LookupResult {
    pub lookup: Lookup,
    pub edges: Vec<PlacedEdge>,
    /// The use placements whose own module context binds nothing
    /// ([`Lookup::Missing`] there), whatever the other contexts answer.
    pub absent: Vec<PlacementKey>,
    /// The use placements whose own module context the resolver could not
    /// decide (a [`Lookup::Limited`] answer there, or a declaration it
    /// cannot place), whatever the other contexts answer.
    pub undecided: Vec<PlacementKey>,
    pub unresolved: Vec<UnresolvedContext>,
}

/// What a module placement is, comparable across the resolvers of two
/// checkouts of one package (a [`PlacementKey`] is not): the Cargo target
/// (kind, name, root file) and the authored route from its crate root,
/// as each module's declared name, file and, where its parent declares
/// that name more than once (`cfg` twins), the declaration's written
/// attributes and position among the same-named declarations with those
/// attributes. Nothing in it is a file-wide index, so editing an unrelated
/// module keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlacementIdentity {
    pub kind: crate::package::manifest::CargoTargetKind,
    pub name: Option<String>,
    pub root: PathBuf,
    pub route: Vec<(String, PathBuf, Option<Twin>)>,
}

/// The written attributes of one of several same-named `mod` declarations
/// in one module, and its position among those with the same attributes.
pub(crate) type Twin = (String, usize);

/// The one unknown context of every use in a language without a placement
/// model.
fn unsupported_language() -> Vec<UnresolvedContext> {
    vec![UnresolvedContext { target: None, reason: UnplacedReason::UnsupportedLanguage }]
}

/// A positive Rust impl's trait and self type, read together from its header.
#[derive(Debug, Clone)]
pub(crate) struct ImplClause {
    pub written: String,
    pub span: TextSpan,
    pub trait_path: Vec<String>,
    pub self_type: Option<(Vec<String>, TextSpan)>,
}

/// See [`PackageResolver::text_use`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TextUseSite {
    pub path: PathBuf,
    pub line: u32,
    /// The declaration that may be used.
    pub name: String,
}

/// A package resolver for one language family and side.
pub(crate) trait PackageResolver: Send + Sync {
    /// The Rust resolver behind this one, for the cross-package layer
    /// (`rust::workspace`), which needs Rust-only lookups.
    fn as_rust(&self) -> Option<&super::rust::RustResolver> {
        None
    }

    /// The binding of one file-local occurrence of `site`, a field-use
    /// occurrence included (proven from the receiver's written type).
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup;

    /// The binding of a declaration's written `extends` or `implements` target.
    fn resolve_relation(&self, _site: &UseSite<'_>, _record: &SymbolRecord, _target: &SymbolRef) -> Lookup {
        Lookup::Limited(ResolutionLimit::UnsupportedForm)
    }

    /// Written impl clauses in the current input, independent of declaration summaries.
    fn impl_clauses(&self, _site: &UseSite<'_>) -> &[ImplClause] {
        &[]
    }

    /// A path in a Rust impl header, read at its written position.
    fn resolve_impl_path(&self, _site: &UseSite<'_>, _byte: u32, _path: &[String]) -> Lookup {
        Lookup::Limited(ResolutionLimit::UnsupportedForm)
    }

    /// A self type's declaration name-token start when file-local lookup proves it.
    fn local_impl_owner(&self, _site: &UseSite<'_>, _self_name: u32) -> Option<u32> {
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

    /// [`resolve`](Self::resolve) with the placement evidence a test search
    /// needs (see [`resolve_capturing`](Self::resolve_capturing)).
    #[cfg(test)]
    fn resolve_scoped(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> LookupResult {
        self.resolve_capturing(site, &mut || self.resolve(site, occurrence))
    }

    /// `lookup`, one of this resolver's answers for a use in `site`, with
    /// the placement evidence of every module context it resolved. A
    /// resolver without a placement model proves no edge, and every use it
    /// answers is in an unknown placement.
    fn resolve_capturing(&self, _site: &UseSite<'_>, lookup: &mut dyn FnMut() -> Lookup) -> LookupResult {
        LookupResult {
            lookup: lookup(),
            edges: Vec::new(),
            absent: Vec::new(),
            undecided: Vec::new(),
            unresolved: unsupported_language(),
        }
    }

    /// The placements of the code at `byte` of `site`: one key per definite
    /// module context in each test target, and the contexts no key covers.
    fn site_placements(&self, _site: &UseSite<'_>, _byte: u32) -> (Vec<PlacementKey>, Vec<UnresolvedContext>) {
        (Vec::new(), unsupported_language())
    }

    /// The placement pairs of a use at `use_byte` that the file's own
    /// lexical scope binds to the declaration at `decl_byte` of the same
    /// file: (use, declaration) in each authored route into the file, so
    /// two routes into one shared file never pair with each other.
    fn lexical_pairs(
        &self, _site: &UseSite<'_>, _use_byte: u32, _decl_byte: u32,
    ) -> (Vec<(PlacementKey, PlacementKey)>, Vec<UnresolvedContext>) {
        (Vec::new(), unsupported_language())
    }

    /// Whether a name-only use in placement `using` may bind a declaration
    /// in placement `endpoint`: the same target, or a binding through the
    /// package library's crate name.
    fn name_only_compatible(&self, _using: PlacementKey, _endpoint: PlacementKey) -> bool {
        false
    }

    /// The identity of `key`, one of this resolver's placements; `None`
    /// for a resolver without a placement model.
    fn placement_identity(&self, _key: PlacementKey) -> Option<PlacementIdentity> {
        None
    }

    /// Whether `key`'s module route passes through a declaration gated by
    /// `#[cfg(test)]`, so its code is test code of its target.
    fn placement_test_gated(&self, _key: PlacementKey) -> bool {
        false
    }

    /// Whether a library, proc-macro or binary target may compile the file
    /// of `site` outside `#[cfg(test)]` through a module route that could not
    /// be proved. `false` for a file no such route could reach.
    fn may_ship_unproven(&self, _site: &UseSite<'_>) -> bool {
        false
    }

    /// Whether two placements of code in one file are the same authored
    /// route into that file in the same target (their modules may differ
    /// by the file's inline modules).
    fn same_file_route(&self, _left: PlacementKey, _right: PlacementKey) -> bool {
        false
    }

    /// Whether the code at `byte` of `site` is inside an import declaration
    /// (`use …;`).
    fn in_import(&self, _site: &UseSite<'_>, _byte: u32) -> bool {
        false
    }

    /// Whether the declaration named at `byte` of `site` can be used by code
    /// that never writes its name where the search looks: a trait
    /// implementation's method (`format!("{page}")` calls `fmt`), a module
    /// (an import reaches into it), an exported macro.
    fn used_implicitly(&self, _site: &UseSite<'_>, _byte: u32) -> bool {
        false
    }

    /// Whether an attribute macro on the function named at `byte` of `site`
    /// may turn it into a test, or into something used under another name.
    fn may_be_rewritten(&self, _site: &UseSite<'_>, _byte: u32) -> bool {
        false
    }

    /// The first place in the package, by path and line, where an attribute or
    /// a format string may use `declaration`: text that is no occurrence, so
    /// no search finds it. Matched by name, also for a declaration the
    /// package no longer has.
    fn text_use(&self, _declaration: &super::ReferenceSeed) -> Option<TextUseSite> {
        None
    }

    /// Every placement of every runnable test declared in `site`.
    fn list_tests(&self, _site: &UseSite<'_>) -> Vec<ListedTest> {
        Vec::new()
    }

    /// Every placement of the runnable test `record` declared in `site`.
    fn test_placements(&self, _site: &UseSite<'_>, _record: &SymbolRecord) -> Vec<TestPlacementFact> {
        vec![TestPlacementFact {
            key: None,
            placement: TestPlacement::Unplaced { reason: UnplacedReason::UnsupportedLanguage, nextest: None },
        }]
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
