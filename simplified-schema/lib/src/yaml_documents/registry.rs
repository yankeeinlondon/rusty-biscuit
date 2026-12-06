//! The registry of YAML document kinds one document context can select.
//!
//! A registry holds every `kind: yaml-schema` definition that claims a kind
//! for documents in one [`FileResolutionContext`]: the shipped definitions
//! ([`ENVELOPE_DEFINITIONS`] and any a host ships itself, prepared by the
//! host and supplied as a [`KindHost`]) and, for [`RegistryScope::WithRoots`], the
//! definitions found directly inside the context's five schema roots (the
//! roots triggers use, [`SchemaRoots::for_document`]). Filenames never decide
//! anything: two definitions claiming one kind are a [`Claim::Duplicate`],
//! whichever root each came from. Kinds compare exactly, so `roster` and
//! `Roster` are different kinds.
//!
//! ## Building
//!
//! ```mermaid
//! flowchart TD
//!     S[shipped definitions] -->|prepared, claims read| R[(claims)]
//!     F[file in a schema root] --> C{top-level kind: yaml-schema?}
//!     C -- no --> X[not a candidate]
//!     C -- yes --> P{admitted, prepared,<br/>claims a finite kind?}
//!     P -- yes --> H[Healthy] --> R
//!     P -- no --> V{inline literal / enum kind<br/>in the authored $schema?}
//!     V -- yes --> Res[Reserved] --> R
//!     V -- no --> I[Incomplete]
//! ```
//!
//! A file at a shipped definition's repository-relative path that claims that
//! definition's kind is the shipped definition's source: it replaces the
//! compiled-in copy and is not a duplicate (an edited checkout definition
//! applies at once). Building never fails: a failed definition, an unreadable
//! file, and an unreadable root are recorded in the registry and decide the
//! selection of the documents they could affect (see [`super::select`]).
//!
//! Building reads local files through the context and a [`SchemaRootSource`];
//! it evaluates nothing, runs no commands, fetches nothing, and writes
//! nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use serde_yaml_ng::Value as YamlValue;
use crate::resolve::ResolvedSchema;
use crate::shipped::PreparationMode;
use crate::{SchemaArm, SchemaError, SchemaRoot, SimplifiedType, claimed_values};

use crate::embedded::{EmbeddedDocument, ShippedSources};
use crate::envelope::ENVELOPE_DEFINITIONS;
use crate::roots::{SchemaRootState, SchemaRoots};
use crate::triggers::discovery::SchemaRootSource;
use crate::triggers::envelope::lexically_declared_kind;

use super::declaration::claim_segments;
use super::load::{load_yaml_document, locating_problem};

/// What a host supplies to a registry: the reserved namespace its kind
/// definitions resolve `Name@<namespace><stem>` imports through, and the
/// prepared shipped definitions (one per [`ENVELOPE_DEFINITIONS`] entry, in
/// that order, then any the host ships itself), from the host's shipped
/// artifact or [`prepare_shipped_definitions_from`].
#[derive(Clone, Copy)]
pub struct KindHost<'a> {
    /// The host's shipped sources.
    pub sources: ShippedSources,
    /// The prepared shipped definitions.
    pub shipped: &'a [ShippedDefinition],
}

/// Which definitions a registry holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryScope {
    /// The shipped definitions only.
    ShippedOnly,
    /// The shipped definitions and those in the context's schema roots.
    WithRoots,
}

impl RegistryScope {
    /// The scope `md` uses: the schema roots are searched inside a
    /// repository, and only the shipped definitions apply outside one.
    #[must_use]
    pub fn for_context(context: &FileResolutionContext) -> Self {
        if context.repository_root().is_some() { Self::WithRoots } else { Self::ShippedOnly }
    }
}

/// Where a definition came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefinitionSource {
    /// Compiled into the binary, named by its repository-relative path.
    Shipped(&'static str),
    /// A file in one of the context's schema roots.
    File(PathBuf),
    /// A definition a registered host supplies; selected only for a kind no
    /// shipped or local definition claims ([`super::select::select_with_registered`]).
    Registered(RegisteredSource),
}

/// The identity of a registered host's definition.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RegisteredSource {
    /// The registered host's name.
    pub host: String,
    /// The definition's bundle-relative path, slash-separated.
    pub path: String,
    /// Where its text was read: the installed file, or a virtual identity for
    /// an embedded bundle. Errors and duplicate claims name it.
    pub file: PathBuf,
}

impl DefinitionSource {
    /// The path that names the definition: the file, or the shipped
    /// definition's repository-relative path.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        match self {
            Self::Shipped(path) => PathBuf::from(path),
            Self::File(path) => path.clone(),
            Self::Registered(source) => source.file.clone(),
        }
    }

    /// A label for messages: the file's path, `built-in <path>`, or
    /// `<host>:<path>` for a registered definition.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Shipped(path) => format!("built-in {path}"),
            Self::File(path) => path.display().to_string(),
            Self::Registered(source) => format!("{}:{}", source.host, source.path),
        }
    }
}

/// A prepared definition of one or more YAML document kinds.
#[derive(Debug)]
pub struct KindDefinition {
    source: DefinitionSource,
    resolved: ResolvedSchema,
    kinds: Vec<String>,
}

impl KindDefinition {
    #[allow(missing_docs)]
    #[must_use]
    pub fn source(&self) -> &DefinitionSource {
        &self.source
    }

    /// The exported `$schema`: the contract of a document of its kinds.
    #[must_use]
    pub fn resolved(&self) -> &ResolvedSchema {
        &self.resolved
    }

    /// The kinds it claims, in first-declared order.
    #[must_use]
    pub fn kinds(&self) -> &[String] {
        &self.kinds
    }
}

/// What a registry knows about one kind.
#[derive(Debug, Clone)]
pub enum Claim {
    /// Exactly one definition claims it.
    Healthy(Arc<KindDefinition>),
    /// More than one definition claims it; the paths are sorted (registered
    /// definitions by host, then definition path).
    Duplicate(Vec<PathBuf>),
    /// The one definition that claims it failed.
    Reserved {
        /// The failed definition.
        file: PathBuf,
        /// Why it failed.
        defect: Arc<SchemaError>,
    },
}

/// A registered host's `kind: yaml-schema` definition, for
/// [`RegisteredKinds`].
#[derive(Debug, Clone)]
pub struct RegisteredDefinition {
    source: RegisteredSource,
    definition: Arc<KindDefinition>,
    sameness: String,
}

impl RegisteredDefinition {
    /// The definition `source` names, whose authored text is `text` and
    /// whose `$schema` the host already resolved as `resolved`. Its claimed
    /// kinds are read by the same rule as a shipped or local definition's.
    ///
    /// `sameness` says which entries are copies of one definition: entries
    /// claiming a kind with equal `sameness` collapse into one claim, and
    /// entries with different `sameness` are a duplicate claim. A host
    /// decides it (for example from host, revision, and path).
    ///
    /// ## Errors
    ///
    /// [`SchemaError::SchemaDocument`] naming `source.file`, spanning the
    /// claim's declaration in `text`, when the export claims no finite set
    /// of kinds, as for a local definition.
    pub fn new(source: RegisteredSource, text: &str, resolved: ResolvedSchema, sameness: impl Into<String>) -> Result<Self, SchemaError> {
        let kinds = claimed_kinds(&resolved, &source.file, text)?;
        let definition = KindDefinition { source: DefinitionSource::Registered(source.clone()), resolved, kinds };
        Ok(Self { source, definition: Arc::new(definition), sameness: sameness.into() })
    }

    /// The prepared definition; its [`KindDefinition::source`] is
    /// [`DefinitionSource::Registered`].
    #[must_use]
    pub fn definition(&self) -> &Arc<KindDefinition> {
        &self.definition
    }

    #[allow(missing_docs)]
    #[must_use]
    pub fn sameness(&self) -> &str {
        &self.sameness
    }

    #[allow(missing_docs)]
    #[must_use]
    pub fn source(&self) -> &RegisteredSource {
        &self.source
    }
}

/// The kinds registered hosts' definitions claim: the lowest-priority tier
/// of YAML kind selection, consulted only for a kind a [`KindRegistry`]
/// establishes is unclaimed ([`super::select::select_with_registered`]).
///
/// Each kind holds a [`Claim::Healthy`] or, for two or more different
/// definitions, a [`Claim::Duplicate`] naming each definition's
/// [`RegisteredSource::file`] sorted by host, then definition path.
#[derive(Debug, Clone, Default)]
pub struct RegisteredKinds {
    claims: BTreeMap<String, Claim>,
}

impl RegisteredKinds {
    /// Indexes `definitions` by the kinds each claims.
    #[must_use]
    pub fn new(definitions: impl IntoIterator<Item = RegisteredDefinition>) -> Self {
        let mut by_kind: BTreeMap<String, Vec<RegisteredDefinition>> = BTreeMap::new();
        for definition in definitions {
            for kind in definition.definition.kinds() {
                by_kind.entry(kind.clone()).or_default().push(definition.clone());
            }
        }
        let claims = by_kind
            .into_iter()
            .map(|(kind, mut claimants)| {
                claimants.sort_by(|a, b| a.source().cmp(b.source()));
                let mut seen = BTreeSet::new();
                // The first copy in host/path order stands for its equals.
                claimants.retain(|claimant| seen.insert(claimant.sameness.clone()));
                let claim = if let [single] = claimants.as_slice() {
                    Claim::Healthy(Arc::clone(&single.definition))
                } else {
                    Claim::Duplicate(claimants.iter().map(|claimant| claimant.source().file.clone()).collect())
                };
                (kind, claim)
            })
            .collect();
        Self { claims }
    }

    /// The claim on `kind`, compared exactly; `None` when no registered
    /// definition claims it.
    #[must_use]
    pub fn claim(&self, kind: &str) -> Option<&Claim> {
        self.claims.get(kind)
    }

    /// Every claimed kind and its claim, in kind order.
    pub fn claims(&self) -> impl Iterator<Item = (&str, &Claim)> {
        self.claims.iter().map(|(kind, claim)| (kind.as_str(), claim))
    }
}

/// A failure that leaves the registry unable to say what some file claims.
#[derive(Debug, Clone)]
pub struct Incomplete {
    /// The definition file, or the schema root that could not be read.
    pub file: PathBuf,
    /// The failure.
    pub problem: Arc<SchemaError>,
}

/// The YAML document kinds one document context can select. See the
/// [module docs](self).
#[derive(Debug, Clone)]
pub struct KindRegistry {
    claims: BTreeMap<String, Claim>,
    incomplete: Vec<Incomplete>,
    root_failures: Vec<Incomplete>,
    roots: SchemaRoots,
    dependencies: Vec<PathBuf>,
    searched: Vec<PathBuf>,
}

/// One definition's contribution before claims are grouped by kind.
enum Entry {
    Healthy(Arc<KindDefinition>),
    Reserved(Arc<SchemaError>),
}

impl KindRegistry {
    /// The registry of `context`.
    ///
    /// `context` must be the document's own context: its package, package
    /// area, tree root, `SCHEMAS_DIR`, and home decide the schema roots.
    /// `source` supplies the roots' file lists and texts (DMLS passes its
    /// unsaved buffers); imports of a discovered definition are read through
    /// `context`, from the
    /// [`buffers`](crate::resolve::buffers) snapshot in force
    /// where it holds one.
    pub fn build(
        context: &FileResolutionContext,
        source: &mut dyn SchemaRootSource,
        scope: RegistryScope,
        host: KindHost<'_>,
    ) -> Self {
        let _discover = crate::timings::stage(crate::ValidationStage::Discover);
        let mut builder = Builder::new(host);
        if scope == RegistryScope::WithRoots {
            builder.discover(context, source);
        }
        builder.finish()
    }

    /// [`Self::build`] reading the schema roots from the filesystem.
    #[cfg(feature = "file")]
    pub fn from_filesystem(context: &FileResolutionContext, scope: RegistryScope, host: KindHost<'_>) -> Self {
        Self::build(context, &mut crate::triggers::discovery::FilesystemRoots, scope, host)
    }

    /// The registry of `definitions` alone: a host's shipped-only registry,
    /// which it builds once per process.
    #[must_use]
    pub fn shipped_from(definitions: &[ShippedDefinition]) -> Self {
        Builder::new(KindHost { sources: ShippedSources::NONE, shipped: definitions }).finish()
    }

    /// What the registry knows about `kind`, compared exactly; `None` when no
    /// definition claims it.
    #[must_use]
    pub fn claim(&self, kind: &str) -> Option<&Claim> {
        self.claims.get(kind)
    }

    /// Every claimed kind and its claim, in kind order.
    pub fn claims(&self) -> impl Iterator<Item = (&str, &Claim)> {
        self.claims.iter().map(|(kind, claim)| (kind.as_str(), claim))
    }

    /// Definitions that failed without revealing a claim, and files that
    /// could not be read, sorted by path. While any exist, a kind no healthy
    /// definition claims cannot be called unclaimed.
    #[must_use]
    pub fn incomplete(&self) -> &[Incomplete] {
        &self.incomplete
    }

    /// Schema roots that could not be read.
    #[must_use]
    pub fn root_failures(&self) -> &[Incomplete] {
        &self.root_failures
    }

    /// The schema roots the registry searched (none for
    /// [`RegistryScope::ShippedOnly`]); a fallback `$schema` bare name is
    /// looked up in them.
    #[must_use]
    pub fn roots(&self) -> &SchemaRoots {
        &self.roots
    }

    /// Files whose content the registry depends on: every file of a searched
    /// root and every file a definition imported. Sorted.
    #[must_use]
    pub fn dependencies(&self) -> &[PathBuf] {
        &self.dependencies
    }

    /// Locations whose appearance can change the registry: the searched
    /// roots and every location a definition's resolution probed. Sorted.
    #[must_use]
    pub fn searched_locations(&self) -> &[PathBuf] {
        &self.searched
    }
}

/// A registry under construction.
struct Builder<'a> {
    host: KindHost<'a>,
    entries: Vec<(String, PathBuf, Entry)>,
    incomplete: Vec<Incomplete>,
    root_failures: Vec<Incomplete>,
    roots: Option<SchemaRoots>,
    dependencies: BTreeSet<PathBuf>,
    searched: BTreeSet<PathBuf>,
    /// Shipped definitions a checkout copy replaces.
    replaced: BTreeSet<&'static str>,
}

impl<'a> Builder<'a> {
    fn new(host: KindHost<'a>) -> Self {
        Self {
            host,
            entries: Vec::new(),
            incomplete: Vec::new(),
            root_failures: Vec::new(),
            roots: None,
            dependencies: BTreeSet::new(),
            searched: BTreeSet::new(),
            replaced: BTreeSet::new(),
        }
    }

    /// Adds the definitions in `context`'s schema roots, read from `source`.
    fn discover(&mut self, context: &FileResolutionContext, source: &mut dyn SchemaRootSource) {
        let roots = match SchemaRoots::for_document(context) {
            Ok(roots) => roots,
            Err(error) => {
                let file = failed_path(&error, context.base_dir());
                self.root_failures.push(Incomplete { file, problem: Arc::new(error) });
                return;
            }
        };
        for root in roots.searched() {
            self.searched.insert(root.path.clone());
            let files = match source.root_files(&root.path) {
                Ok(files) => files,
                Err(error) => {
                    self.root_failures.push(Incomplete { file: root.path.clone(), problem: Arc::new(error) });
                    continue;
                }
            };
            self.add_root_files(context, &roots, source, files);
        }
        // A root whose folder does not exist yet is a searched missing
        // location: the source may hold a definition there that is not saved.
        // A folder that exists but is skipped (a file, or a symlinked
        // package root) stays skipped.
        let mut absent = BTreeSet::new();
        for entry in roots.entries() {
            if let SchemaRootState::Absent(folder) = &entry.state
                && std::fs::symlink_metadata(folder).is_err()
                && absent.insert(folder.clone())
            {
                let files = source.absent_root_files(folder);
                self.add_root_files(context, &roots, source, files);
            }
        }
        self.roots = Some(roots);
    }

    /// Adds each of a root's `files` read through `source`.
    fn add_root_files(
        &mut self,
        context: &FileResolutionContext,
        roots: &SchemaRoots,
        source: &mut dyn SchemaRootSource,
        files: Vec<PathBuf>,
    ) {
        for file in files {
            self.dependencies.insert(file.clone());
            match source.root_file_text(&file) {
                Ok(text) => self.add_candidate(context, roots, file, &text),
                Err(error) => self.incomplete.push(Incomplete { file, problem: Arc::new(error) }),
            }
        }
    }

    /// Adds `file`, whose text is `text`, when it is a definition.
    fn add_candidate(&mut self, context: &FileResolutionContext, roots: &SchemaRoots, file: PathBuf, text: &str) {
        let Some(candidate) = Candidate::classify(text) else {
            return;
        };
        let shipped = shipped_identity(context, &file, self.host.shipped);
        let (prepared, observed) = crate::resolve::observed::collect(|| {
            prepare_candidate(&file, text, roots.search_paths(), context, self.host.sources)
        });
        self.dependencies.extend(observed.read);
        self.searched.extend(observed.searched);
        let (kinds, entry) = match prepared {
            Ok(definition) => {
                let definition = Arc::new(definition);
                (definition.kinds.clone(), Entry::Healthy(definition))
            }
            Err(defect) => {
                let revealed = candidate.revealed_claims();
                let defect = Arc::new(defect);
                if revealed.is_empty() {
                    self.incomplete.push(Incomplete { file, problem: defect });
                    return;
                }
                (revealed, Entry::Reserved(defect))
            }
        };
        if let Some(shipped) = shipped
            && kinds.iter().any(|kind| shipped_claims(self.host.shipped, shipped, kind))
        {
            self.replaced.insert(shipped);
        }
        for kind in kinds {
            let entry = match &entry {
                Entry::Healthy(definition) => Entry::Healthy(Arc::clone(definition)),
                Entry::Reserved(defect) => Entry::Reserved(Arc::clone(defect)),
            };
            self.entries.push((kind, file.clone(), entry));
        }
    }

    /// Adds every shipped definition no checkout copy replaced and groups
    /// the claims.
    fn finish(mut self) -> KindRegistry {
        for shipped in self.host.shipped {
            if self.replaced.contains(shipped.path) {
                continue;
            }
            match &shipped.prepared {
                Ok(definition) => {
                    for kind in &definition.kinds {
                        self.entries.push((kind.clone(), PathBuf::from(shipped.path), Entry::Healthy(Arc::clone(definition))));
                    }
                }
                Err(defect) => {
                    self.incomplete.push(Incomplete { file: PathBuf::from(shipped.path), problem: Arc::clone(defect) });
                }
            }
        }
        self.incomplete.sort_by(|a, b| a.file.cmp(&b.file));
        KindRegistry {
            claims: group_claims(self.entries),
            incomplete: self.incomplete,
            root_failures: self.root_failures,
            roots: self.roots.unwrap_or_else(SchemaRoots::none),
            dependencies: self.dependencies.into_iter().collect(),
            searched: self.searched.into_iter().collect(),
        }
    }
}

/// Groups each kind's entries into its claim; two or more is a duplicate
/// naming every file, independent of discovery order.
fn group_claims(entries: Vec<(String, PathBuf, Entry)>) -> BTreeMap<String, Claim> {
    let mut by_kind: BTreeMap<String, Vec<(PathBuf, Entry)>> = BTreeMap::new();
    for (kind, file, entry) in entries {
        by_kind.entry(kind).or_default().push((file, entry));
    }
    by_kind
        .into_iter()
        .map(|(kind, mut claimants)| {
            let claim = if claimants.len() == 1 {
                match claimants.pop().expect("one claimant") {
                    (_, Entry::Healthy(definition)) => Claim::Healthy(definition),
                    (file, Entry::Reserved(defect)) => Claim::Reserved { file, defect },
                }
            } else {
                let mut files: Vec<PathBuf> = claimants.into_iter().map(|(file, _)| file).collect();
                files.sort();
                files.dedup();
                Claim::Duplicate(files)
            };
            (kind, claim)
        })
        .collect()
}

/// A shipped definition and its preparation, as a host supplies it in a
/// [`KindHost`].
pub struct ShippedDefinition {
    path: &'static str,
    prepared: Result<Arc<KindDefinition>, Arc<SchemaError>>,
}

impl ShippedDefinition {
    /// The definition at `path` as the host's accepted shipped artifact
    /// recorded it: its lowered export and the kinds it claims.
    #[must_use]
    pub fn accepted(path: &'static str, resolved: ResolvedSchema, kinds: Vec<String>) -> Self {
        let definition = KindDefinition { source: DefinitionSource::Shipped(path), resolved, kinds };
        Self { path, prepared: Ok(Arc::new(definition)) }
    }

    /// The definition's repository-relative path.
    #[must_use]
    pub fn path(&self) -> &'static str {
        self.path
    }

    /// The prepared definition, or why its preparation failed.
    pub fn prepared(&self) -> Result<&Arc<KindDefinition>, &Arc<SchemaError>> {
        self.prepared.as_ref()
    }
}

impl std::fmt::Debug for ShippedDefinition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShippedDefinition").field("path", &self.path).field("prepared", &self.prepared.is_ok()).finish()
    }
}

/// Every shipped definition ([`ENVELOPE_DEFINITIONS`]) prepared from its
/// text with `sources`: the host's fallback when its shipped artifact (or
/// the artifact's section) was refused. A host prepares them once per
/// process.
#[must_use]
pub fn prepare_shipped_definitions(sources: ShippedSources) -> Vec<ShippedDefinition> {
    prepare_shipped_definitions_from(ENVELOPE_DEFINITIONS, sources)
}

/// [`prepare_shipped_definitions`] over a host's own definition table, for a
/// host that ships kind definitions beyond [`ENVELOPE_DEFINITIONS`]. Each
/// document is prepared with `documents` as its embedded table.
#[must_use]
pub fn prepare_shipped_definitions_from(
    documents: &[EmbeddedDocument<'static>],
    sources: ShippedSources,
) -> Vec<ShippedDefinition> {
    documents
        .iter()
        .map(|document| {
            crate::note_work!(ShippedRuntimePreparation);
            ShippedDefinition {
                path: document.path,
                prepared: prepare_shipped(document.path, documents, sources, PreparationMode::Runtime)
                    .map(Arc::new)
                    .map_err(Arc::new),
            }
        })
        .collect()
}

/// Prepares the shipped definition at `path` from `documents` in `mode`;
/// shipped-artifact generation passes [`PreparationMode::Uncached`].
///
/// ## Errors
///
/// The definition's resolution error, or a claim error when its export
/// claims no finite set of kinds.
pub fn prepare_shipped(
    path: &'static str,
    documents: &[EmbeddedDocument<'static>],
    sources: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<KindDefinition, SchemaError> {
    let resolved = crate::resolve::prepare_embedded_yaml_schema_with_mode(path, documents, sources, mode)?;
    let text = documents.iter().find(|document| document.path == path).map_or("", |document| document.text);
    let kinds = claimed_kinds(&resolved, Path::new(path), text)?;
    Ok(KindDefinition { source: DefinitionSource::Shipped(path), resolved, kinds })
}

/// Whether the shipped definition at `path` claims `kind`.
fn shipped_claims(shipped: &[ShippedDefinition], path: &str, kind: &str) -> bool {
    shipped
        .iter()
        .find(|shipped| shipped.path == path)
        .and_then(|shipped| shipped.prepared.as_ref().ok())
        .is_some_and(|definition| definition.kinds.iter().any(|claimed| claimed == kind))
}

/// The shipped definition `file` is the source of, by repository-relative
/// path: `file` relative to the context's repository root, compared as
/// `/`-joined components. `file` may exist only as an unsaved buffer, so only
/// its nearest existing ancestor is canonicalized.
fn shipped_identity(context: &FileResolutionContext, file: &Path, shipped: &[ShippedDefinition]) -> Option<&'static str> {
    let root = context.repository_root()?;
    let root = biscuit_file::canonicalize_simplified(root).unwrap_or_else(|_| root.to_path_buf());
    let file = crate::resolve::buffers::SourceBuffers::key(file);
    let relative = file.strip_prefix(root).ok()?.to_path_buf();
    let mut segments = Vec::new();
    for component in relative.components() {
        let Component::Normal(segment) = component else {
            return None;
        };
        segments.push(segment.to_str()?.to_string());
    }
    let relative = segments.join("/");
    shipped.iter().map(ShippedDefinition::path).find(|path| *path == relative)
}

/// Prepares a discovered definition: admitted against the shipped
/// `yaml-schema` definition, its export resolved in `context`, its kinds read.
fn prepare_candidate(
    file: &Path,
    text: &str,
    schema_roots: &[PathBuf],
    context: &FileResolutionContext,
    sources: ShippedSources,
) -> Result<KindDefinition, SchemaError> {
    let resolved = crate::resolve::prepare_yaml_schema_text(file, text, schema_roots, context, sources)?;
    let kinds = claimed_kinds(&resolved, file, text)?;
    Ok(KindDefinition { source: DefinitionSource::File(file.to_path_buf()), resolved, kinds })
}

/// The kinds `resolved`, the export of the definition at `file` whose
/// authored text is `text`, claims: the one rule for shipped, local, and
/// registered definitions.
fn claimed_kinds(resolved: &ResolvedSchema, file: &Path, text: &str) -> Result<Vec<String>, SchemaError> {
    claimed_values(resolved, "kind").map_err(|problem| claim_error(file, &problem, text))
}

/// The error for a definition whose export claims no finite set of kinds.
/// Its `span` is the claim's declaration ([`claim_segments`]) in `text`, the
/// definition's authored text, located as the whole-YAML check locates it
/// (a claim an arm's file reference supplied has no node of its own, so
/// the nearest node on its path stands in).
pub(crate) fn claim_error(file: &Path, problem: &crate::ClaimProblem, text: &str) -> SchemaError {
    let span = load_yaml_document(text, file).ok().and_then(|loaded| loaded.byte_range(&locating_problem(&claim_segments(problem))));
    SchemaError::SchemaDocument {
        path: file.to_path_buf(),
        message: format!("the exported `$schema` claims no document kind: {problem}"),
        source: None,
        span,
        parser_message: None,
    }
}

/// The path an error names, for an unreadable root.
fn failed_path(error: &SchemaError, fallback: &Path) -> PathBuf {
    match error {
        SchemaError::Io { path, .. } => path.clone(),
        _ => fallback.to_path_buf(),
    }
}

/// A file in a schema root that claims `kind: yaml-schema`.
enum Candidate {
    /// It parsed; its authored document.
    Parsed(YamlValue),
    /// It does not parse but lexically claims the kind.
    Malformed,
}

impl Candidate {
    /// `None` for a file that is not a definition (any other `kind`, no
    /// `kind`, a non-mapping root, or unparseable text that does not claim
    /// `kind: yaml-schema`).
    fn classify(text: &str) -> Option<Self> {
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        match crate::numeric::load_admitted_yaml(body) {
            Ok(value) => (value.get("kind").and_then(YamlValue::as_str) == Some("yaml-schema")).then_some(Self::Parsed(value)),
            Err(_) => lexically_declared_kind(body, &["yaml-schema"]).is_some().then_some(Self::Malformed),
        }
    }

    /// The kinds a failed definition still reveals: the string choices of an
    /// inline `literal(...)` or `enum(...)` `kind` in its authored `$schema`
    /// (each inline root-union arm included), read without resolving
    /// anything.
    fn revealed_claims(&self) -> Vec<String> {
        let Self::Parsed(document) = self else {
            return Vec::new();
        };
        let Some(export) = document.get("$schema") else {
            return Vec::new();
        };
        let Ok(schema) = crate::parse_yaml_schema(export) else {
            return Vec::new();
        };
        let shapes: Vec<&crate::SchemaShape> = match &schema {
            SchemaRoot::Single(shape) => vec![shape],
            SchemaRoot::Union(arms) => arms
                .iter()
                .filter_map(|arm| match arm {
                    SchemaArm::Inline(shape) => Some(shape),
                    SchemaArm::FileRef(_) => None,
                })
                .collect(),
        };
        let mut kinds = Vec::new();
        for shape in shapes {
            let Some(definition) = shape.properties.get("kind") else {
                continue;
            };
            let atoms: Vec<&crate::PropertyAtom> = match definition {
                crate::PropertyDef::Single(atom) => vec![atom],
                crate::PropertyDef::Union(atoms) => atoms.iter().collect(),
            };
            for atom in atoms {
                for kind in inline_choices(atom) {
                    if !kind.is_empty() && !kinds.contains(&kind) {
                        kinds.push(kind);
                    }
                }
            }
        }
        kinds
    }
}

/// The string choices of an inline `literal(...)` or `enum(...)` atom.
fn inline_choices(atom: &crate::PropertyAtom) -> Vec<String> {
    use crate::{Constraint, TypeExpr};
    if atom.is_array {
        return Vec::new();
    }
    match &atom.ty {
        TypeExpr::Primitive(SimplifiedType::Literal) => {
            atom.literal_value().and_then(|value| value.as_str()).map(str::to_string).into_iter().collect()
        }
        TypeExpr::Primitive(SimplifiedType::Enum) => atom
            .constraints
            .iter()
            .find_map(|constraint| match constraint {
                Constraint::Members(members) => Some(members.clone()),
                _ => None,
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}
