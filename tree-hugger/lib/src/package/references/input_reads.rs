//! Repository files a package's Rust code reads by a path it spells:
//! `include_str!` and `include_bytes!` embeds, and literal joins onto the
//! package's manifest directory or the repository root.
//!
//! Each source's [`InputReadFact`]s are part of its analysis
//! ([`Capability::InputReads`]) and cached with it. They hold paths relative
//! to their [`ReadAnchor`], never a checkout location, so one stored
//! analysis serves every checkout of the same bytes. [`package_input_reads`]
//! resolves them to repository-relative paths and places each read in the
//! package's Cargo targets. User contract: `tree-hugger/docs/input-reads.md`.

use std::path::{Component, Path, PathBuf};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::inventory::{InaccessibleSource, InventoryFile, PackageInventory};
use super::resolver::{self, ResolverContext, ResolverFamily, ResolverInput, UseSite};
use super::search::in_file_name;
use crate::blast_radius::UnplacedReason;
use crate::change::CachePolicy;
use crate::file::query::{Capability, SymbolQuery};
use crate::package::manifest::CargoTargetKind;
use crate::shared::{FileSymbolIndex, ProgrammingLanguage, SymbolId, SymbolKindV2, SymbolScope, TextSpan};

/// What a read's path is relative to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadAnchor {
    /// The directory of the file that wrote it (`include_str!("../x.md")`).
    DeclaringFile,
    /// The package's manifest directory (`manifest_dir!()`,
    /// `env!("CARGO_MANIFEST_DIR")`); `..` components climb above it.
    ManifestRoot,
    /// The repository root (`repo_root()`, `repository_root()`,
    /// `workspace_root()`).
    RepositoryRoot,
    /// A full path written as a plain literal (an entry in a table of
    /// documents) in a file that reads through a root somewhere. It may be
    /// written from the repository root or from the package, so it resolves
    /// to both.
    Listed,
}

/// How the file reaches the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadKind {
    /// Compiled into the target (`include_str!`, `include_bytes!`).
    Embed,
    /// Opened at run time through a path.
    Read,
}

/// One read as the source spells it. Holds nothing about where the file
/// is checked out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputReadFact {
    /// The path literal; for a `concat!` embed, from its first literal to
    /// its last; for a chain of joins, the last joined literal.
    pub span: TextSpan,
    /// `/`-separated and relative to [`Self::anchor`], without `.` and with
    /// any `..` leading.
    pub path: String,
    pub anchor: ReadAnchor,
    pub kind: ReadKind,
    /// A join onto a root: it reads the path or anything below it, by whole
    /// components. Resolution keeps this only for a path two or more
    /// components deep that does not hold the package itself.
    pub directory_prefix: bool,
    /// Inside an item gated by `#[cfg(test)]` (or a module whose inner
    /// attributes say so) or inside a test function, by this file alone.
    pub test_context: bool,
    /// The start byte of the name of the innermost named item around the
    /// literal (function, constant, static, module, type, trait or macro),
    /// which is how [`InputRead::owner`] finds its record: a constant's
    /// record spans only its name.
    pub owner_name_start: Option<u32>,
}

/// The declaration a read sits in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadOwner {
    pub id: SymbolId,
    /// The in-file qualified name.
    pub qualified_name: String,
    pub kind: SymbolKindV2,
    pub declaration_span: TextSpan,
    pub is_test: bool,
    pub is_runnable_test: bool,
}

/// One Cargo target that compiles a read's code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadTarget {
    pub kind: CargoTargetKind,
    pub name: Option<String>,
    /// The code is test code in this target: an integration test target,
    /// a module route through a `#[cfg(test)]` declaration, or
    /// [`InputReadFact::test_context`].
    pub test_context: bool,
}

/// What a read means for the package's tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "role", content = "reason")]
pub enum ReadRole {
    /// An embed in a library, proc-macro or binary target outside test
    /// code: the file is part of the shipped product.
    ShippedEmbed,
    /// A read or embed in test code of some target.
    TestRead,
    /// A read only non-test code of library and binary targets performs,
    /// or code only examples and benchmarks compile. A test may still reach
    /// it through a helper; following callers is the caller's work.
    NonTestRead,
    /// No target placement is known for the code.
    Unplaced(UnplacedReason),
}

/// One resolved read of a package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InputRead {
    /// The reading file's identity.
    pub reader: PathBuf,
    /// `None` for a read outside any declaration.
    pub owner: Option<ReadOwner>,
    pub fact: InputReadFact,
    /// The repository-relative, `/`-separated paths the read names: one,
    /// or for [`ReadAnchor::Listed`] the repository spelling and then the
    /// package spelling (deduplicated). A spelling that leaves the
    /// repository is dropped.
    pub paths: Vec<String>,
    /// [`InputReadFact::directory_prefix`] after resolution.
    pub directory_prefix: bool,
    pub targets: Vec<ReadTarget>,
    pub role: ReadRole,
    /// An embed outside test code that is no [`ReadRole::ShippedEmbed`], in a
    /// file a library, proc-macro or binary may compile through a route that
    /// could not be proved (a conditional or competing module declaration, or
    /// a module a macro may generate).
    pub may_ship: bool,
}

impl InputRead {
    /// Whether the read names `repo_path` (repository-relative,
    /// `/`-separated): exactly, or below it by whole components for a
    /// directory read.
    pub fn matches(&self, repo_path: &str) -> bool {
        self.paths.iter().any(|path| {
            repo_path == path
                || (self.directory_prefix
                    && repo_path.strip_prefix(path.as_str()).is_some_and(|rest| rest.starts_with('/')))
        })
    }
}

/// Every read of one package.
#[derive(Debug, Clone, Default)]
pub struct InputReadReport {
    /// By reader path, then position.
    pub reads: Vec<InputRead>,
    /// Rust sources that could not be analyzed; their reads are unknown.
    pub failed: Vec<InaccessibleSource>,
}

fn reads_query() -> SymbolQuery {
    SymbolQuery::new().capabilities([Capability::Declarations, Capability::Flags, Capability::InputReads])
}

/// Every input read of the Rust sources of `inventory`, whose scope root is
/// the package's manifest directory, resolved against the checkout at
/// `repo_root`.
pub fn package_input_reads(inventory: &PackageInventory, repo_root: &Path, cache: CachePolicy<'_>) -> InputReadReport {
    let query = reads_query();
    let rust: Vec<&InventoryFile> =
        inventory.files.iter().filter(|file| file.source.language() == ProgrammingLanguage::Rust).collect();
    let analyzed: Vec<(&InventoryFile, Result<FileSymbolIndex, String>)> = rust
        .into_par_iter()
        .map(|file| {
            let source = file.source.clone();
            let result = match cache {
                CachePolicy::Use(cache) => cache.query(source, &query).map(|cached| cached.result),
                CachePolicy::Disabled => source.query(&query),
            };
            let index = result.map_err(|error| error.to_string()).map(|result| {
                let prefix = result.name_prefix().to_string();
                let mut index = result.index;
                for record in &mut index.symbols {
                    record.identity.qualified_name = in_file_name(&record.identity, &prefix);
                }
                index
            });
            (file, index)
        })
        .collect();

    let mut report = InputReadReport::default();
    let mut ok = Vec::new();
    for (file, index) in analyzed {
        match index {
            Ok(index) => ok.push((file, index)),
            Err(message) => report.failed.push(InaccessibleSource { path: file.path.clone(), message }),
        }
    }
    if ok.iter().all(|(_, index)| index.input_reads.as_ref().is_none_or(Vec::is_empty)) {
        return report;
    }

    let repo_root = crate::file_identity(repo_root);
    let manifest = relative_parts(&inventory.scope.root, &repo_root);
    let cargo_package = matches!(inventory.config.cargo_manifest(), Ok(Some((manifest, _))) if manifest.package.is_some());
    let inputs: Vec<ResolverInput<'_>> =
        ok.iter().map(|(file, index)| ResolverInput { path: &file.path, source: &file.source, index }).collect();
    let cx = ResolverContext { scope: &inventory.scope, config: &inventory.config, inventory, files: &inputs };
    let placements = cargo_package.then(|| resolver::build(ResolverFamily::Rust, &cx));

    for (file, index) in &ok {
        let reader = relative_parts(&file.path, &repo_root);
        let site = UseSite { path: &file.path, source: &file.source, index };
        for fact in index.input_reads.iter().flatten() {
            let (paths, directory_prefix) = resolve(fact, reader.as_deref(), manifest.as_deref());
            if paths.is_empty() {
                continue;
            }
            let (targets, role, may_ship) = match &placements {
                None => (Vec::new(), ReadRole::Unplaced(UnplacedReason::NoCargoPackage), false),
                Some(resolver) => {
                    let (keys, unresolved) = resolver.site_placements(&site, fact.span.start_byte);
                    let targets: Vec<ReadTarget> = keys
                        .into_iter()
                        .filter_map(|key| {
                            let identity = resolver.placement_identity(key)?;
                            let test_context = fact.test_context
                                || identity.kind == CargoTargetKind::Test
                                || resolver.placement_test_gated(key);
                            Some(ReadTarget { kind: identity.kind, name: identity.name, test_context })
                        })
                        .collect();
                    let reason = unresolved.first().map_or(UnplacedReason::NoCrateRoot, |context| context.reason);
                    let role = role(fact.kind, &targets, reason);
                    let may_ship = fact.kind == ReadKind::Embed
                        && !fact.test_context
                        && role != ReadRole::ShippedEmbed
                        && resolver.may_ship_unproven(&site);
                    (targets, role, may_ship)
                }
            };
            report.reads.push(InputRead {
                reader: file.path.clone(),
                owner: owner(index, fact),
                fact: fact.clone(),
                paths,
                directory_prefix,
                targets,
                role,
                may_ship,
            });
        }
    }
    report
}

fn role(kind: ReadKind, targets: &[ReadTarget], unplaced: UnplacedReason) -> ReadRole {
    let compiled = |target: &&ReadTarget| matches!(target.kind, CargoTargetKind::Lib | CargoTargetKind::ProcMacro | CargoTargetKind::Bin);
    let tested = |target: &&ReadTarget| target.test_context && matches!(target.kind, CargoTargetKind::Lib | CargoTargetKind::ProcMacro | CargoTargetKind::Bin | CargoTargetKind::Test);
    if kind == ReadKind::Embed && targets.iter().filter(compiled).any(|target| !target.test_context) {
        ReadRole::ShippedEmbed
    } else if targets.iter().any(|target| tested(&target)) {
        ReadRole::TestRead
    } else if targets.is_empty() {
        ReadRole::Unplaced(unplaced)
    } else {
        ReadRole::NonTestRead
    }
}

/// The record of the item around `fact`.
fn owner(index: &FileSymbolIndex, fact: &InputReadFact) -> Option<ReadOwner> {
    let start = fact.owner_name_start?;
    index
        .symbols
        .iter()
        .filter(|record| record.scope != SymbolScope::Local)
        .find(|record| record.source.name_span.as_ref().is_some_and(|name| name.start_byte == start))
        .map(|record| ReadOwner {
            id: record.id.clone(),
            qualified_name: record.identity.qualified_name.clone(),
            kind: record.kind,
            declaration_span: record.source.declaration_span.clone(),
            is_test: record.visibility.is_test,
            is_runnable_test: record.visibility.is_runnable_test,
        })
}

/// `path` below `root` as normal components; `None` outside it.
fn relative_parts(path: &Path, root: &Path) -> Option<Vec<String>> {
    path.strip_prefix(root)
        .ok()?
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str().map(str::to_string),
            _ => None,
        })
        .collect()
}

/// `relative` (`/`-separated, `..` allowed) below `base`; `None` when it
/// leaves the repository.
fn join(base: &[String], relative: &str) -> Option<Vec<String>> {
    let mut parts = base.to_vec();
    for component in relative.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other.to_string()),
        }
    }
    (!parts.is_empty()).then_some(parts)
}

/// The repository paths `fact` names for a reader at `reader` in a package
/// at `manifest` (both repository-relative), and whether it reads below
/// them.
fn resolve(fact: &InputReadFact, reader: Option<&[String]>, manifest: Option<&[String]>) -> (Vec<String>, bool) {
    let declaring = reader.and_then(|reader| reader.split_last()).map(|(_, dir)| dir);
    let candidates: Vec<Vec<String>> = match fact.anchor {
        ReadAnchor::DeclaringFile => declaring.and_then(|dir| join(dir, &fact.path)).into_iter().collect(),
        ReadAnchor::ManifestRoot => manifest.and_then(|dir| join(dir, &fact.path)).into_iter().collect(),
        ReadAnchor::RepositoryRoot => join(&[], &fact.path).into_iter().collect(),
        ReadAnchor::Listed => {
            let mut both: Vec<Vec<String>> = join(&[], &fact.path).into_iter().collect();
            if let Some(package) = manifest.and_then(|dir| join(dir, &fact.path))
                && !both.contains(&package)
            {
                both.push(package);
            }
            both
        }
    };
    // A single top-level directory says nothing about which file is read,
    // and a directory holding the package is where it lives, not an input.
    let directory_prefix = fact.directory_prefix
        && candidates.iter().all(|path| {
            path.len() >= 2 && !manifest.is_some_and(|manifest| manifest.starts_with(path))
        });
    (candidates.into_iter().map(|path| path.join("/")).collect(), directory_prefix)
}
