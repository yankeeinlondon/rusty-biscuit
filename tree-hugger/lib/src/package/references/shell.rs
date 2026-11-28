//! The Bash and Zsh package resolver (script imports).
//!
//! A shell function is visible to whatever the script runs after the
//! definition executes, so a bare command is proven only by an
//! order-sensitive reading of its script: exactly one provider of the name
//! (a definition in the script, or an unconditional `source`/`.` of an
//! in-scope file that provides it, transitively) ends before the command,
//! and nothing else in the script can provide or remove it. Operands are
//! followed only when they name one file whatever the working directory:
//! a literal absolute path, or a literal suffix of a script-directory
//! anchor ([`bash`](super::bash), [`zsh`](super::zsh)). Everything else is
//! a [`ResolutionLimit`]. User contract: `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use facts::{Facts, Operand};

use super::inventory::PackageScope;
use super::resolver::{Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::file::source_file::{SourceFile, file_identity};
use crate::shared::{FileSymbolIndex, Occurrence, OccurrenceKind, SymbolKindV2, SymbolScope};

use ResolutionLimit as Limit;

/// `source` chains deeper than this are not followed.
const MAX_DEPTH: usize = 32;

/// How a script-directory anchor's directory is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AnchorProof {
    /// The anchor expands to an absolute directory by itself (Zsh `:A`).
    Absolute,
    /// The anchor is the path the script was sourced through (Bash
    /// `BASH_SOURCE`): proven only for a script another in-scope script
    /// sources by a literal absolute path.
    AbsoluteEntry,
}

/// Whether `suffix` is a literal path tail: no expansion, quoting or
/// escape, and (`quoted` false) no glob or word-splitting character.
pub(crate) fn literal_suffix(suffix: &str, quoted: bool) -> bool {
    let special: &[char] = if quoted {
        &['$', '`', '\\', '"', '\'']
    } else {
        &['$', '`', '\\', '"', '\'', '*', '?', '[', ']', '{', '}', '~', '(', ')', ';', '&', '|', '<', '>', ' ', '\t']
    };
    !suffix.is_empty() && !suffix.contains(special) && !suffix.contains('\n')
}

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    Box::new(ShellResolver::new(cx))
}

struct Script {
    source: SourceFile,
    /// In-file qualified names of the non-local function records.
    functions: HashSet<String>,
    facts: OnceLock<Arc<Facts>>,
}

impl Script {
    fn facts(&self) -> Arc<Facts> {
        self.facts.get_or_init(|| Arc::new(Facts::parse(self.source.source(), self.source.language()))).clone()
    }
}

struct ShellResolver {
    scope: PackageScope,
    files: HashMap<PathBuf, Script>,
    /// Scripts some other script sources, unconditionally, by a literal
    /// absolute path.
    absolute_entries: OnceLock<HashSet<PathBuf>>,
    /// Use-site facts by source hash (a base-mode site is not an input).
    site_facts: Mutex<HashMap<String, Arc<Facts>>>,
}

type Res<T> = Result<T, Limit>;
type Found = Option<(Target, Vec<RouteStep>)>;

/// One script being read: its path, facts and function records.
struct Reading<'r> {
    path: &'r Path,
    facts: Arc<Facts>,
    functions: &'r dyn Fn(&str) -> bool,
}

impl ShellResolver {
    fn new(cx: &ResolverContext<'_>) -> Self {
        let files = cx
            .files
            .iter()
            .map(|input| {
                let script = Script {
                    source: input.source.clone(),
                    functions: function_records(input.index).collect(),
                    facts: OnceLock::new(),
                };
                (input.path.to_path_buf(), script)
            })
            .collect();
        Self { scope: cx.scope.clone(), files, absolute_entries: OnceLock::new(), site_facts: Mutex::new(HashMap::new()) }
    }

    fn facts_of_site(&self, site: &UseSite<'_>) -> Arc<Facts> {
        if let Some(file) = self.files.get(site.path)
            && file.source.hash() == site.source.hash()
        {
            return file.facts();
        }
        let mut memo = self.site_facts.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        memo.entry(site.source.hash().to_string())
            .or_insert_with(|| Arc::new(Facts::parse(site.source.source(), site.source.language())))
            .clone()
    }

    fn absolute_entries(&self) -> &HashSet<PathBuf> {
        self.absolute_entries.get_or_init(|| {
            let mut entries = HashSet::new();
            for script in self.files.values() {
                for source in script.facts().sources.iter().filter(|source| !source.conditional) {
                    if let Operand::Absolute(written) = &source.operand
                        && let Ok(Some(path)) = self.in_scope(Path::new(written))
                    {
                        entries.insert(path);
                    }
                }
            }
            entries
        })
    }

    /// The input a path names, `None` for an in-scope path no captured
    /// script has (sourcing it defines nothing the package declares).
    fn in_scope(&self, path: &Path) -> Res<Option<PathBuf>> {
        let lexical = normalize(path);
        let path = if lexical.starts_with(&self.scope.root) { lexical } else { identity(&lexical) };
        if !path.starts_with(&self.scope.root) || !self.scope.contains(&path) {
            return Err(Limit::OutsideScope);
        }
        Ok(self.files.contains_key(&path).then_some(path))
    }

    /// The file a `source` operand of the script at `path` names.
    fn operand_file(&self, path: &Path, operand: &Operand) -> Res<Option<PathBuf>> {
        match operand {
            Operand::Absolute(written) => self.in_scope(Path::new(written)),
            Operand::Anchored { suffix, proof } => {
                if *proof == AnchorProof::AbsoluteEntry && !self.absolute_entries().contains(path) {
                    return Err(Limit::DynamicImport);
                }
                let dir = path.parent().ok_or(Limit::DynamicImport)?;
                self.in_scope(&dir.join(suffix))
            }
            Operand::Unresolvable(limit) => Err(*limit),
        }
    }

    /// The one provider of `name` in a script, for a command at `pos`
    /// (`usize::MAX` for everything the script defines once it has run).
    fn provider(&self, reading: &Reading<'_>, name: &str, pos: usize, visiting: &mut HashSet<PathBuf>, depth: usize) -> Res<Found> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let facts = &reading.facts;
        if let Some(limit) = facts.opaque {
            return Err(limit);
        }
        if facts.unsets_functions {
            return Err(Limit::UnmodeledScopeRule);
        }
        enum Provider {
            Local { top_level: bool },
            Sourced { conditional: bool, found: (Target, Vec<RouteStep>) },
        }
        let mut providers: Vec<(usize, Provider)> = facts
            .functions
            .iter()
            .filter(|function| function.name == name)
            .map(|function| (function.start, Provider::Local { top_level: function.top_level }))
            .collect();
        for source in &facts.sources {
            let Some(file) = self.operand_file(reading.path, &source.operand)? else { continue };
            if !visiting.insert(file.clone()) {
                return Err(Limit::UnsupportedForm);
            }
            let script = &self.files[&file];
            let functions = |qualified: &str| script.functions.contains(qualified);
            let inner = Reading { path: &file, facts: script.facts(), functions: &functions };
            let found = self.provider(&inner, name, usize::MAX, visiting, depth + 1);
            visiting.remove(&file);
            if let Some((target, mut route)) = found? {
                route.insert(0, RouteStep { kind: RouteKind::Import, path: reading.path.to_path_buf(), span: source.span.clone() });
                providers.push((source.start, Provider::Sourced { conditional: source.conditional, found: (target, route) }));
            }
        }
        let (start, provider) = match providers.len() {
            0 => return Ok(None),
            1 => providers.remove(0),
            _ => return Err(Limit::AmbiguousBinding),
        };
        // Used before the definition runs or the file is sourced.
        if start >= pos {
            return Err(Limit::UnsupportedForm);
        }
        match provider {
            Provider::Local { top_level: false } | Provider::Sourced { conditional: true, .. } => {
                Err(Limit::ConditionalDeclaration)
            }
            Provider::Local { top_level: true } => {
                if !(reading.functions)(name) {
                    return Err(Limit::UnsupportedForm);
                }
                Ok(Some((Target { path: reading.path.to_path_buf(), qualified_name: name.to_string() }, Vec::new())))
            }
            Provider::Sourced { found, .. } => Ok(Some(found)),
        }
    }
}

impl PackageResolver for ShellResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let name = occurrence.target.name.as_str();
        let facts = self.facts_of_site(site);
        let pos = occurrence.span.start_byte as usize;
        if occurrence.kind != OccurrenceKind::Call || facts.commands.get(&pos).map(String::as_str) != Some(name) {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        let records: HashSet<String> = function_records(site.index).collect();
        let functions = |qualified: &str| records.contains(qualified);
        let reading = Reading { path: site.path, facts, functions: &functions };
        let mut visiting = HashSet::from([site.path.to_path_buf()]);
        match self.provider(&reading, name, pos, &mut visiting, 0) {
            Ok(Some((target, route))) => Lookup::Unique { target, route },
            // A script also runs with the functions of whatever sourced it
            // or exported them into its environment.
            Ok(None) if self.files.values().any(|script| script.functions.contains(name)) => {
                Lookup::Limited(Limit::UnsupportedForm)
            }
            Ok(None) => Lookup::Missing,
            Err(limit) => Lookup::Limited(limit),
        }
    }
}

fn function_records(index: &FileSymbolIndex) -> impl Iterator<Item = String> + '_ {
    index
        .symbols
        .iter()
        .filter(|record| record.scope != SymbolScope::Local && record.kind == SymbolKindV2::Function)
        .map(|record| record.identity.qualified_name.clone())
}

/// `path` with `.` and `..` folded away, without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The file identity of `path`, or of its directory joined with its name
/// when the file itself does not exist (a removed script).
fn identity(path: &Path) -> PathBuf {
    if path.exists() {
        return file_identity(path);
    }
    match (path.parent(), path.file_name()) {
        (Some(dir), Some(name)) => file_identity(dir).join(name),
        _ => path.to_path_buf(),
    }
}
