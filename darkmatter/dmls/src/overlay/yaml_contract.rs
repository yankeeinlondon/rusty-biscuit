//! The prepared contract of each open YAML document: everything judging the
//! document needs that reads files, prepared on the registry worker beside
//! the document's kind registry and served from memory until an input
//! changes.
//!
//! A [`PreparedYaml`] holds the selected schema with its compiled validators
//! ([`YamlContract`]), or the error selecting or preparing it; the facts of
//! a fallback `$schema` reference ([`SchemaReferenceFacts`]); for a document
//! whose kind checks resolve its own imports (`schema`, `yaml-schema`), its
//! whole judgment; for a `kind: schema` / `kind: yaml-schema` document, the
//! resolution of its named types; and for a root-`$schema` contract, the
//! files its named types import. Building the document's overlay only looks it up and
//! judges the current data against it, passively.
//!
//! A configuration file ([`ConfigurationFile::select`]) is prepared against
//! its location's compiled-in contract before, and instead of, kind or
//! `$schema` selection; it reads no file.
//!
//! An entry is keyed on what it was prepared from: the document's
//! declaration (its authored `kind` and root `$schema`,
//! [`LoadedYamlDocument::declaration_key`]), its context, and its kind
//! registry's version; and, only when its preparation depends on the whole
//! text, the text: the `schema` / `yaml-schema` kinds, whose checks read
//! files, and the callable catalog kinds (`expression-schema`,
//! `mutation-schema`), whose callable semantics are judged while the contract
//! is prepared. A data
//! edit of any other document therefore keeps the key, and the contract
//! judges the new data with no file read, resolution, or compilation.
//!
//! The three steps mirror [`super::registry`]'s, so the overlay lock is never
//! held across the I/O:
//!
//! ```text
//! begin (lock: key, kinds, buffers) ─▶ run (no lock: resolve, compile, hash)
//!     ─▶ install (lock: newest wins; a change meanwhile leaves it stale)
//! ```
//!
//! An entry goes stale when a file it read changes (a watched event, a save,
//! or an open buffer's edit, compared by xxHash), when a source appears or
//! disappears at a location it probed, on any change while its preparation
//! failed (its error may name a file that does not exist yet), and on a
//! rescan. A stale entry keeps serving its key until it is prepared again;
//! an entry under another key is never served, so a changed `kind` or
//! `$schema` never shows an earlier selection's results, and a failure always
//! replaces the success before it.
//!
//! An entry prepared before its registered hosts' presentation was
//! ([`HostPresentation`]) keeps what its own was prepared from, and the first
//! lookup after that one is installed prepares it again from the same texts
//! ([`YamlContracts::present`]).
//!
//! [`HostPresentation`]: super::hosts::HostPresentation

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use biscuit_hash::xx_hash_bytes;
use darkmatter::config::registration::RegisteredHosts;
use darkmatter::markdown::compose::file_resolution_context_identity;
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema, Route, YamlContract, YamlValidation};
use simplified_schema::yaml_documents::LoadedYamlDocument;
use simplified_schema::resolve::buffers::{self, SourceBuffers};
use simplified_schema::resolve::observed;
use simplified_schema::resolve::presentation::with_legacy_sharing;
use simplified_schema::yaml_documents::KindRegistry;
use simplified_schema::{SchemaError, parse_selected_standalone_schema_document};

use super::hosts::{HostPresentation, InstalledHosts};
use super::references::SchemaReferenceFacts;
use crate::config_contracts::ConfigurationFile;
use crate::context::DocumentResolution;
use super::registry::InstalledKinds;
use super::yaml_document::{hash_files, present, source_hash};
use super::sequence_states::{self, DispatchObservation, Finding};
use super::{FrontmatterAst, NamedTypeCatalog, OverlayCache, StandaloneNamedTypes, error_dependencies};
use crate::work_counters;
use crate::workspace::watch::WatchedFolder;

/// What one YAML document's preparation produced.
pub(super) struct PreparedYaml {
    /// Distinct for every installed preparation.
    pub(super) version: u64,
    /// The selected schema; `Ok(None)` when none is selected.
    pub(super) contract: Result<Option<YamlContract>, Arc<SchemaError>>,
    /// The whole judgment, for a document whose kind checks read files; it
    /// judged the text the entry's key names.
    pub(super) validation: Option<Arc<YamlValidation>>,
    pub(super) schema_references: Arc<SchemaReferenceFacts>,
    /// The named-type resolution of a `kind: schema` / `kind: yaml-schema`
    /// document (whose key names its text).
    pub(super) standalone: Option<StandaloneNamedTypes>,
    /// The files a root-`$schema` contract's named types import; empty on
    /// the kind route.
    pub(super) named_types: Arc<NamedTypeCatalog>,
    /// The text of each other file a failed callable catalog's related
    /// locations name, keyed as the (resolved) error names it, so its
    /// diagnostic ranges them without reading.
    pub(super) catalog_sources: CatalogSources,
    pub(super) sequence_findings: Arc<[Finding]>,
}

/// The text of each file a [`SchemaError::CallableCatalog`]'s related
/// locations name, other than the catalog itself.
pub type CatalogSources = Arc<HashMap<PathBuf, Arc<str>>>;

/// One document's installed preparation and what it read.
struct Entry {
    key: u64,
    prepared: Arc<PreparedYaml>,
    /// The same selection prepared under the editor's compatibility
    /// projection ([`with_legacy_sharing`]), which hover reads; `None` when
    /// the contract stores no definition (the projection would equal it) or
    /// the projection failed.
    presentation: Option<Arc<EffectiveSchema>>,
    /// Set until the presentation of the hosts it was prepared under is.
    awaited: Option<AwaitedPresentation>,
    /// Every source read, with its xxHash (its open buffer's, else the
    /// file's).
    deps: Vec<(PathBuf, u64)>,
    /// Every location probed, with whether a source was there.
    probes: Vec<(PathBuf, bool)>,
    /// [`super::keyed_roots`] of the folders its recursive references
    /// searched.
    search_roots: Vec<PathBuf>,
    /// The folders a watch must cover for `deps` and `probes`.
    folders: Vec<WatchedFolder>,
    failed: bool,
    stale: bool,
    seq: u64,
}

/// What a contract's presentation was prepared from, to prepare it again.
struct AwaitedPresentation {
    /// The [`InstalledHosts::version`] it was prepared under.
    hosts: u64,
    text: Arc<str>,
    path: PathBuf,
    /// The document's own context.
    context: FileResolutionContext,
    registry: Arc<KindRegistry>,
    /// The texts the contract read and the files it selected.
    sources: SourceBuffers,
}

impl AwaitedPresentation {
    /// The presentation under `hosts`. Reads nothing the contract did not.
    fn prepare(&self, hosts: &Arc<RegisteredHosts>) -> Option<Arc<EffectiveSchema>> {
        let loaded = LoadedYamlDocument::load(&self.text, &self.path).ok()?;
        super::over_retained_reads(&self.sources, || {
            with_legacy_sharing(|| {
                contract_of(&loaded, &self.context, Arc::clone(&self.registry), Some(Arc::clone(hosts)))
            })
        })
        .ok()
        .flatten()
        .map(|contract| Arc::clone(contract.effective()))
    }
}

/// A change recorded while a preparation ran, replayed at install.
#[derive(Clone)]
enum Change {
    Path(PathBuf),
    All,
}

/// Every open YAML document's prepared contract.
#[derive(Default)]
pub(super) struct YamlContracts {
    /// Keyed by document path.
    entries: HashMap<PathBuf, Entry>,
    /// The text-derived part of each document's key, memoized by the text's
    /// xxHash: `None` when the text does not load.
    declarations: HashMap<PathBuf, (u64, Option<u64>)>,
    epoch: u64,
    next_seq: u64,
    next_version: u64,
    /// Running preparations: sequence number to the epoch they began at.
    in_flight: HashMap<u64, u64>,
    changes: Vec<(u64, Change)>,
}

/// A preparation [`YamlContracts::begin`] started, run by [`Self::run`]
/// without the overlay lock.
pub(super) struct ContractJob {
    path: PathBuf,
    text: Arc<str>,
    key: u64,
    context: FileResolutionContext,
    kinds: Option<InstalledKinds>,
    hosts: Option<InstalledHosts>,
    workspace_roots: Vec<PathBuf>,
    sources: SourceBuffers,
    epoch: u64,
    seq: u64,
}

/// A finished [`ContractJob`], for [`YamlContracts::install`].
pub(super) struct PreparedJob {
    path: PathBuf,
    key: u64,
    epoch: u64,
    seq: u64,
    contract: Result<Option<YamlContract>, Arc<SchemaError>>,
    presentation: Option<Arc<EffectiveSchema>>,
    awaited: Option<AwaitedPresentation>,
    validation: Option<Arc<YamlValidation>>,
    schema_references: Arc<SchemaReferenceFacts>,
    standalone: Option<StandaloneNamedTypes>,
    named_types: Arc<NamedTypeCatalog>,
    catalog_sources: CatalogSources,
    sequence_findings: Arc<[Finding]>,
    deps: Vec<(PathBuf, u64)>,
    probes: Vec<(PathBuf, bool)>,
    search_roots: Vec<PathBuf>,
    folders: Vec<WatchedFolder>,
}

impl YamlContracts {
    /// The key a preparation of `text`, the YAML document at `path`, is
    /// installed under in `context` (of `generation`), or `None` when there
    /// is nothing to prepare: the document does not load.
    pub(super) fn key(
        &mut self,
        text: &str,
        path: &Path,
        context: &FileResolutionContext,
        generation: u64,
        kinds: Option<&InstalledKinds>,
        hosts: Option<&InstalledHosts>,
    ) -> Option<u64> {
        let text_hash = xx_hash_bytes(text.as_bytes());
        let declaration = match self.declarations.get(path) {
            Some((hash, declaration)) if *hash == text_hash => *declaration,
            _ => {
                let declaration = declaration_part(text, path, text_hash);
                self.declarations.insert(path.to_path_buf(), (text_hash, declaration));
                declaration
            }
        }?;
        let mut bytes = Vec::with_capacity(32);
        bytes.extend_from_slice(&declaration.to_le_bytes());
        bytes.extend_from_slice(&file_resolution_context_identity(context).to_le_bytes());
        bytes.extend_from_slice(&generation.to_le_bytes());
        bytes.extend_from_slice(&kinds.map_or(0, |kinds| kinds.version).to_le_bytes());
        // A changed registration can change which definition claims a kind.
        bytes.extend_from_slice(&hosts.map_or(0, |hosts| hosts.version).to_le_bytes());
        Some(xx_hash_bytes(&bytes))
    }

    /// How many sources the installed preparation of `path` read.
    #[cfg(test)]
    pub(super) fn dependency_count(&self, path: &Path) -> Option<usize> {
        self.entries.get(path).map(|entry| entry.deps.len())
    }

    /// The preparation installed for `path` under `key`, stale or not.
    pub(super) fn lookup(&self, path: &Path, key: u64) -> Option<&Arc<PreparedYaml>> {
        self.entries.get(path).filter(|entry| entry.key == key).map(|entry| &entry.prepared)
    }

    /// What hover reads of the preparation [`Self::lookup`] returns, when
    /// it differs.
    pub(super) fn presentation(&self, path: &Path, key: u64) -> Option<&Arc<EffectiveSchema>> {
        self.entries.get(path).filter(|entry| entry.key == key)?.presentation.as_ref()
    }

    /// Prepares the presentation of `path` under `key` again, if the one its
    /// registered hosts' waits for is installed. The contract keeps its
    /// version.
    pub(super) fn present(&mut self, path: &Path, key: u64, installed: &InstalledHosts) {
        let Some(entry) = self.entries.get_mut(path).filter(|entry| entry.key == key) else { return };
        let Some(awaited) = entry.awaited.as_ref().filter(|awaited| awaited.hosts == installed.version) else { return };
        match &installed.presentation {
            HostPresentation::Pending => return,
            HostPresentation::Ready(hosts) => {
                if let Some(presentation) = awaited.prepare(hosts) {
                    entry.presentation = Some(presentation);
                }
            }
            HostPresentation::Failed => {}
        }
        entry.awaited = None;
    }

    /// Advances with every install.
    pub(super) fn installs(&self) -> u64 {
        self.next_version
    }

    /// Whether `path` has a preparation installed under `key` that no change
    /// has marked stale. A lookup only.
    pub(super) fn is_fresh(&self, path: &Path, key: u64) -> bool {
        self.entries.get(path).is_some_and(|entry| entry.key == key && !entry.stale)
    }

    /// Starts preparing `path` under `key`, unless it is fresh. Cheap: the
    /// [`ContractJob`] copies its inputs and reads nothing.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn begin(
        &mut self,
        path: &Path,
        text: Arc<str>,
        key: u64,
        context: &FileResolutionContext,
        kinds: Option<InstalledKinds>,
        hosts: Option<InstalledHosts>,
        workspace_roots: &[PathBuf],
        sources: &SourceBuffers,
    ) -> Option<ContractJob> {
        if self.is_fresh(path, key) {
            return None;
        }
        self.next_seq += 1;
        self.in_flight.insert(self.next_seq, self.epoch);
        Some(ContractJob {
            path: path.to_path_buf(),
            text,
            key,
            context: context.clone(),
            kinds,
            hosts,
            workspace_roots: workspace_roots.to_vec(),
            sources: sources.clone(),
            epoch: self.epoch,
            seq: self.next_seq,
        })
    }

    /// Installs a finished preparation, unless one that began later already
    /// has. A change recorded while it ran that touches what it read leaves
    /// it stale (without re-reading: a touched file counts as changed).
    ///
    /// ## Returns
    ///
    /// Whether the document's preparation is fresh afterwards.
    pub(super) fn install(&mut self, job: PreparedJob) -> bool {
        self.in_flight.remove(&job.seq);
        let changes: Vec<Change> =
            self.changes.iter().filter(|(epoch, _)| *epoch > job.epoch).map(|(_, change)| change.clone()).collect();
        match self.in_flight.values().min() {
            Some(oldest) => self.changes.retain(|(epoch, _)| epoch > oldest),
            None => self.changes.clear(),
        }
        if self.entries.get(&job.path).is_some_and(|entry| entry.seq > job.seq) {
            return self.is_fresh(&job.path, job.key);
        }
        self.next_version += 1;
        let failed = job.contract.is_err();
        let mut entry = Entry {
            key: job.key,
            prepared: Arc::new(PreparedYaml {
                version: self.next_version,
                contract: job.contract,
                validation: job.validation,
                schema_references: job.schema_references,
                standalone: job.standalone,
                named_types: job.named_types,
                catalog_sources: job.catalog_sources,
                sequence_findings: job.sequence_findings,
            }),
            presentation: job.presentation,
            awaited: job.awaited,
            deps: job.deps,
            probes: job.probes,
            search_roots: job.search_roots,
            folders: job.folders,
            failed,
            stale: false,
            seq: job.seq,
        };
        entry.stale = changes.iter().any(|change| match change {
            Change::All => true,
            Change::Path(path) => affected(&entry, path, None),
        });
        let fresh = !entry.stale;
        self.entries.insert(job.path, entry);
        fresh
    }

    fn record_change(&mut self, change: Change) {
        self.epoch += 1;
        if !self.in_flight.is_empty() {
            self.changes.push((self.epoch, change));
        }
    }

    /// Marks stale every preparation a change at one of `paths` (a watched
    /// event or a save) affects, comparing each file read with its recorded
    /// hash first, through the open buffers in `sources`.
    ///
    /// ## Returns
    ///
    /// The affected documents.
    pub(super) fn invalidate_paths(&mut self, paths: &[PathBuf], sources: &SourceBuffers) -> BTreeSet<PathBuf> {
        let mut owners = BTreeSet::new();
        for path in paths {
            let path = &SourceBuffers::key(path);
            self.record_change(Change::Path(path.clone()));
            for (document, entry) in &mut self.entries {
                if affected(entry, path, Some(sources)) {
                    entry.stale = true;
                    owners.insert(document.clone());
                }
            }
        }
        owners
    }

    /// [`Self::invalidate_paths`] for an open buffer's text at `path`
    /// changing (or the buffer closing), as `sources` now holds it.
    pub(super) fn set_buffer(&mut self, path: &Path, sources: &SourceBuffers) -> BTreeSet<PathBuf> {
        let mut owners = BTreeSet::new();
        let path = SourceBuffers::key(path);
        self.record_change(Change::Path(path.clone()));
        for (document, entry) in &mut self.entries {
            let recorded = entry.deps.iter().find(|(dep, _)| *dep == path).map(|(_, hash)| *hash);
            let probed = entry.probes.iter().find(|(probe, _)| *probe == path).map(|(_, existed)| *existed);
            let changed = match (recorded, probed) {
                (None, None) => false,
                _ if entry.failed => true,
                (Some(hash), _) => source_hash(&path, sources) != Some(hash),
                (None, Some(existed)) => present(&path, sources) != existed,
            };
            if changed {
                entry.stale = true;
                owners.insert(document.clone());
            }
        }
        owners
    }

    /// Marks every preparation stale: a rescan, a configuration change, or a
    /// package-manifest change.
    pub(super) fn invalidate_all(&mut self) {
        self.record_change(Change::All);
        for entry in self.entries.values_mut() {
            entry.stale = true;
        }
    }

    /// Drops a closed document's preparation.
    pub(super) fn forget(&mut self, path: &Path) {
        self.entries.remove(path);
        self.declarations.remove(path);
    }

    /// The folders the installed preparations read from or probed.
    pub(super) fn watch_folders(&self) -> impl Iterator<Item = WatchedFolder> + '_ {
        self.entries.values().flat_map(|entry| entry.folders.iter().cloned())
    }

    /// Every folder an installed preparation searched recursively.
    pub(super) fn search_roots(&self) -> impl Iterator<Item = &PathBuf> {
        self.entries.values().flat_map(|entry| &entry.search_roots)
    }
}

impl OverlayCache {
    /// The named-type resolution prepared with the contract of `text`, the
    /// standalone schema YAML document at `path`; empty until one is
    /// prepared for this text and context. A lookup only.
    pub(super) fn prepared_standalone(
        &mut self,
        path: &Path,
        text: &str,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
    ) -> StandaloneNamedTypes {
        let Ok(context) = resolution.context() else {
            return StandaloneNamedTypes::default();
        };
        let kinds = super::schema::trigger_boundary(path, workspace_roots).and_then(|_| self.triggers.lookup_kinds(path));
        let hosts = self.hosts.lookup(context);
        self.contracts
            .key(text, path, context, resolution.generation(), kinds.as_ref(), hosts.as_ref())
            .and_then(|key| self.contracts.lookup(path, key))
            .and_then(|prepared| prepared.standalone.clone())
            .unwrap_or_default()
    }
}

/// The text-derived part of a document's key: its declaration, and its text
/// when its preparation reads the text as a whole. `None` when the text does
/// not load.
fn declaration_part(text: &str, path: &Path, text_hash: u64) -> Option<u64> {
    let loaded = LoadedYamlDocument::load(text, path).ok()?;
    // The kinds whose checks read files are exactly the schema-document
    // kinds whose named types are resolved here; a callable catalog's
    // preparation judges its whole text.
    let whole_text = loaded.kind_checks_read_files() || is_callable_catalog(&loaded);
    let mut bytes = loaded.declaration_key().to_le_bytes().to_vec();
    if whole_text {
        bytes.extend_from_slice(&text_hash.to_le_bytes());
    }
    Some(xx_hash_bytes(&bytes))
}

/// Whether `loaded` claims a callable catalog kind (`expression-schema`,
/// `mutation-schema`).
fn is_callable_catalog(loaded: &LoadedYamlDocument) -> bool {
    matches!(
        loaded.loaded().value.get("kind").and_then(serde_yaml_ng::Value::as_str),
        Some("expression-schema" | "mutation-schema")
    )
}

/// Whether a change at `path` affects `entry`. A failed preparation is
/// affected by any change. A file it read is affected when its hash now
/// differs (`sources` compares through the open buffers; `None` skips the
/// comparison, so the file counts as changed); a probed location by any
/// change there or to a folder above it, and a searched folder by any file
/// the search may select.
///
/// WHY a probed location is not compared with what was recorded there: it
/// was recorded after preparation, so a file created while preparation ran
/// is recorded as present though the preparation never saw it.
fn affected(entry: &Entry, path: &Path, sources: Option<&SourceBuffers>) -> bool {
    if entry.failed {
        return true;
    }
    if let Some((_, recorded)) = entry.deps.iter().find(|(dep, _)| dep == path) {
        return sources.is_none_or(|sources| source_hash(path, sources) != Some(*recorded));
    }
    entry.probes.iter().any(|(probe, _)| probe.starts_with(path))
        || super::found_by_search(path, &entry.search_roots, entry.deps.iter().map(|(dep, _)| dep.as_path()))
}

impl ContractJob {
    /// Prepares the document: selects and compiles its contract, selects
    /// its `$schema` references, runs file-reading kind checks, resolves a
    /// standalone schema's named types, and hashes everything read. All of a
    /// preparation's I/O, through the open buffers, touching no shared
    /// state.
    pub(super) fn run(self) -> PreparedJob {
        work_counters::record_yaml_preparation();
        let Self { path, text, key, context, kinds, hosts, workspace_roots, sources, epoch, seq } = self;
        // WHY one retained-read scope around the whole preparation: the
        // contract, its projection, the kind checks, a standalone schema's
        // own resolution, and the authoring facts (`$schema` previews and
        // links, the named-type catalog, the suggestion lint) must all
        // describe the files the first selection chose and the texts it
        // read, never a closer match or save that lands in between.
        let ((prepared, mut observed), read, selections) = buffers::with(&sources, || {
            buffers::with_reads_retained(|| {
                buffers::recording_with_selections(|| observed::collect(|| prepare(&path, &text, &context, kinds, hosts, &workspace_roots)))
            })
        });
        // WHY each dependency is hashed from the text preparation first read
        // (`read_sources`), not read again: a save after that read must
        // leave a hash the next check finds changed, so both views advance.
        let mut read_sources = sources.clone();
        for (path, text) in read {
            read_sources.insert(&path, text);
        }
        let Prepared { mut contract, presentation, awaited, validation, schema_references, standalone, named_types, mut deps, dispatch } = prepared;
        let awaited = awaited.map(|(hosts, registry)| {
            let mut sources = read_sources.clone();
            sources.insert_selections(&selections);
            AwaitedPresentation { hosts, text, path: path.clone(), context: context.for_source(&path), registry, sources }
        });
        let mut catalog_sources = CatalogSources::default();
        if let Err(error) = &contract
            && let Some((resolved, texts)) = resolve_catalog_related(error, &path, &context, &workspace_roots, &sources, &mut observed)
        {
            contract = Err(Arc::new(resolved));
            catalog_sources = Arc::new(texts);
        }
        deps.extend(observed.read);
        for target in dispatch.targets {
            deps.push(target.path.clone());
            read_sources.insert(&target.path, target.text);
        }
        let mut probes = schema_references.probes();
        for (probe, existed) in &mut probes {
            *existed |= sources.get(probe).is_some();
        }
        let mut seen: std::collections::HashSet<PathBuf> = probes.iter().map(|(probe, _)| probe.clone()).collect();
        for probe in observed.searched {
            if seen.insert(probe.clone()) {
                let existed = present(&probe, &sources);
                probes.push((probe, existed));
            }
        }
        for probe in dispatch.observations {
            if probe.kind == darkmatter::markdown::compose::expression::data::ObservationKind::MissingProbe {
                let path = PathBuf::from(probe.entry);
                if seen.insert(path.clone()) {
                    probes.push((path, false));
                }
            }
        }
        // Compared with event and buffer paths in one spelling.
        let deps: Vec<PathBuf> = deps.iter().map(|dep| SourceBuffers::key(dep)).collect();
        let probes: Vec<(PathBuf, bool)> =
            probes.into_iter().map(|(probe, existed)| (SourceBuffers::key(&probe), existed)).collect();
        let deps = hash_files(deps.iter(), &read_sources);
        let folders = watched_folders(deps.iter().map(|(dep, _)| dep).chain(probes.iter().map(|(probe, _)| probe)));
        PreparedJob {
            path,
            key,
            epoch,
            seq,
            contract,
            presentation,
            awaited,
            validation,
            schema_references,
            standalone,
            named_types,
            catalog_sources,
            sequence_findings: dispatch.findings.into(),
            deps,
            probes,
            search_roots: super::keyed_roots(observed.search_roots),
            folders,
        }
    }
}

/// Resolves a catalog's related locations to editor files when their source
/// matches. An embedded declaration without a matching file keeps its
/// embedded source identity for a textual diagnostic.
fn resolve_catalog_related(
    error: &SchemaError,
    path: &Path,
    context: &FileResolutionContext,
    workspace_roots: &[PathBuf],
    sources: &SourceBuffers,
    observed: &mut observed::Observed,
) -> Option<(SchemaError, HashMap<PathBuf, Arc<str>>)> {
    let SchemaError::CallableCatalog { path: catalog, message, span, related, fault } = error else {
        return None;
    };
    let mut texts = HashMap::new();
    let related = related
        .iter()
        .map(|entry| {
            let mut entry = entry.clone();
            let embedded = darkmatter::markdown::compose::expression::catalog::embedded_catalog_source(&entry.file);
            let file = if entry.file.is_absolute() {
                entry.file.clone()
            } else {
                let path = biscuit_file::PathIdentity::new(path);
                let workspace = workspace_roots.iter()
                    .filter(|root| path.starts_with(&biscuit_file::PathIdentity::new(root)))
                    .max_by_key(|root| root.components().count());
                context.repository_root().or(workspace.map(PathBuf::as_path)).unwrap_or(context.cwd()).join(&entry.file)
            };
            if file != path && file != *catalog && !texts.contains_key(&file) {
                let text = sources.get(&file).cloned().or_else(|| work_counters::read_to_string(&file).ok().map(Arc::from));
                if text.is_some() || present(&file, sources) {
                    observed.read.insert(file.clone());
                }
                observed.searched.insert(file.clone());
                if let Some(text) = text.filter(|text| embedded.is_none_or(|embedded| &**text == embedded)) {
                    texts.insert(file.clone(), text);
                } else {
                    return entry;
                }
            }
            entry.file = file;
            entry
        })
        .collect();
    let resolved = SchemaError::CallableCatalog { path: catalog.clone(), message: message.clone(), span: span.clone(), related, fault: fault.clone() };
    Some((resolved, texts))
}

/// What [`prepare`] produced, before its reads are hashed.
struct Prepared {
    contract: Result<Option<YamlContract>, Arc<SchemaError>>,
    presentation: Option<Arc<EffectiveSchema>>,
    /// The [`InstalledHosts::version`] whose pending presentation the
    /// contract's awaits, and the kinds to prepare it again under.
    awaited: Option<(u64, Arc<KindRegistry>)>,
    validation: Option<Arc<YamlValidation>>,
    schema_references: Arc<SchemaReferenceFacts>,
    standalone: Option<StandaloneNamedTypes>,
    named_types: Arc<NamedTypeCatalog>,
    deps: Vec<PathBuf>,
    dispatch: DispatchObservation,
}

fn prepare(
    path: &Path,
    text: &str,
    context: &FileResolutionContext,
    kinds: Option<InstalledKinds>,
    hosts: Option<InstalledHosts>,
    workspace_roots: &[PathBuf],
) -> Prepared {
    let mut prepared = Prepared {
        contract: Ok(None),
        presentation: None,
        awaited: None,
        validation: None,
        schema_references: Arc::default(),
        standalone: None,
        named_types: Arc::default(),
        deps: Vec::new(),
        dispatch: DispatchObservation::default(),
    };
    let Ok(loaded) = LoadedYamlDocument::load(text, path) else {
        return prepared;
    };
    let outer_context = context;
    let context = context.for_source(path);
    // A configuration file's contract is fixed by its location; its `kind`
    // and `$schema` are data, and no registry is consulted.
    if let Some(file) = ConfigurationFile::select(path, outer_context) {
        let contract = |resolved: &simplified_schema::resolve::ResolvedSchema| {
            DarkmatterSchemas::new(context.clone())
                .prepare_configuration_contract(resolved.clone(), file.definition(), path)
                .map_err(Arc::new)
        };
        prepared.contract = file.resolved().and_then(contract).map(Some);
        if let Ok(Some(ordinary)) = &prepared.contract
            && !ordinary.effective().layered_definitions().is_empty()
        {
            prepared.presentation = file.presented().ok().and_then(|resolved| contract(resolved).ok()).map(|contract| Arc::clone(contract.effective()));
        }
        return prepared;
    }
    let (registry, presentation_registry) = match kinds {
        Some(kinds) => (kinds.registry, kinds.presentation),
        None => (darkmatter::markdown::schemas::shipped_kind_registry(), None),
    };
    let schema_roots = registry.roots().search_paths().to_vec();
    let (hosts, presentation_hosts, awaited_hosts) = match hosts {
        Some(installed) if !installed.hosts.is_empty() => (
            Some(installed.hosts),
            installed.presentation.ready().cloned(),
            installed.presentation.is_pending().then_some(installed.version),
        ),
        _ => (None, None, None),
    };
    if let Some(hosts) = &hosts {
        // Whole YAML has no Markdown trigger selection. A single installed
        // sequence contract can classify its literal dispatch references.
        let mut profiles = hosts.claims().iter().filter_map(|claim| match claim {
            darkmatter::config::registration::HostClaim::Agreed { profile, .. } if profile.markdown_sequence_states().is_some() => Some(profile),
            _ => None,
        });
        if let Some(profile) = profiles.next() && profiles.next().is_none() {
            use darkmatter::markdown::compose::DataRuntime;
            use darkmatter::markdown::schemas::slots::SlotSession;
            let session = SlotSession::for_context(DataRuntime::new(), &context)
                .with_slot_limits(crate::slot_jobs::DMLS_SLOT_LIMITS);
            prepared.dispatch = sequence_states::observe_dispatch(
                path, text, loaded.json(), profile, &context, &session, std::time::SystemTime::now(),
            );
        }
    }
    // The projection runs in the caller's retained-read scope
    // (`ContractJob::run`), so it reads the texts the ordinary contract read,
    // from the projected registry and registrations, and its reads join the
    // same observation, so one invalidation advances both.
    let contract = contract_of(&loaded, &context, Arc::clone(&registry), hosts.clone()).map_err(Arc::new);
    if let Ok(Some(ordinary)) = &contract
        && !ordinary.effective().layered_definitions().is_empty()
    {
        let registry = presentation_registry.unwrap_or_else(|| Arc::clone(&registry));
        prepared.awaited = awaited_hosts.map(|hosts| (hosts, Arc::clone(&registry)));
        let hosts = presentation_hosts.or_else(|| hosts.clone());
        prepared.presentation = with_legacy_sharing(|| contract_of(&loaded, &context, registry, hosts))
            .ok()
            .flatten()
            .map(|contract| Arc::clone(contract.effective()));
    }
    // A callable catalog whose semantics failed is still claimed by its
    // kind: its root `$schema`, if any, is never a fallback contract.
    let kind_route = match &contract {
        Ok(Some(contract)) => matches!(contract.route(), Route::Kind(_)),
        Err(error) => matches!(**error, SchemaError::KindSelection { .. } | SchemaError::CallableCatalog { .. }),
        Ok(None) => false,
    };
    match &contract {
        // A definition's own files are the registry's to track.
        Ok(Some(contract)) if *contract.route() == Route::RootSchema => {
            prepared.deps.extend(contract.effective().dependencies().iter().cloned());
        }
        Err(error) => prepared.deps.extend(error_dependencies(error)),
        _ => {}
    }
    if let Ok(Some(contract)) = &contract
        && contract.checks_read_files()
    {
        prepared.validation = Some(Arc::new(contract.validate(&loaded)));
    }
    // A `kind: schema` / `kind: yaml-schema` document is a schema document,
    // read as its selected definition accepted it (as the overlay reads it);
    // the named types its own declarations reference are resolved here.
    if loaded.kind_checks_read_files() {
        let accepted = match &contract {
            Ok(Some(contract)) => contract.effective().data_copy(loaded.json()).into_owned(),
            _ => loaded.json().clone(),
        };
        if let Ok(Some(model)) = parse_selected_standalone_schema_document(text, path, &accepted) {
            let (resolved, deps) = OverlayCache::resolve_standalone(&model, workspace_roots, outer_context);
            prepared.deps.extend(deps);
            prepared.standalone = Some(resolved);
        }
    }
    // A root `$schema` that is not data is the document's own contract:
    // the files its named types import serve its authoring, as a Markdown
    // document's inline `$schema` imports do.
    if !kind_route
        && let Some(schema) = loaded.json().get("$schema")
        && let Ok(schema) = serde_yaml_ng::to_value(schema)
    {
        let base_dir = path.parent().unwrap_or(path);
        let catalog = NamedTypeCatalog::build_tolerant(&schema, base_dir, &schema_roots, &context);
        prepared.deps.extend(catalog.dependencies().cloned());
        prepared.named_types = Arc::new(catalog);
    }
    if let Some(ast) = FrontmatterAst::parse_yaml_document(text, kind_route).ast
        && ast.schema_entry().is_some()
    {
        let assembled = matches!(contract, Ok(Some(_)));
        let facts = SchemaReferenceFacts::select_in(&ast, text, path, Ok(&schema_roots), &context, assembled);
        prepared.deps.extend(facts.selected().cloned());
        prepared.schema_references = Arc::new(facts);
    }
    prepared.contract = contract;
    prepared
}

/// The contract `loaded` selects among `registry`'s kinds and, as the lowest
/// tier, the ones `hosts` registers.
fn contract_of(
    loaded: &LoadedYamlDocument,
    context: &FileResolutionContext,
    registry: Arc<KindRegistry>,
    hosts: Option<Arc<RegisteredHosts>>,
) -> Result<Option<YamlContract>, SchemaError> {
    let schemas = DarkmatterSchemas::new(context.clone()).with_kind_registry(registry);
    let schemas = match hosts {
        Some(hosts) => schemas.with_registered_hosts(hosts),
        None => schemas,
    };
    schemas.prepare_yaml_contract(loaded)
}

/// The folder of each of `paths`, watched as present, or from its nearest
/// existing ancestor when it does not exist.
fn watched_folders<'a>(paths: impl Iterator<Item = &'a PathBuf>) -> Vec<WatchedFolder> {
    let mut seen = std::collections::HashSet::new();
    paths
        .filter_map(|path| path.parent())
        .filter(|folder| seen.insert(folder.to_path_buf()))
        .map(|folder| WatchedFolder {
            folder: folder.to_path_buf(),
            absent_base: (!folder.is_dir())
                .then(|| folder.ancestors().skip(1).find(|ancestor| ancestor.is_dir()).map(Path::to_path_buf))
                .flatten(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A document's contract is keyed by the installed registrations'
    /// version, so an install that changes them re-prepares it even when
    /// nothing else invalidated the contract.
    #[test]
    fn the_contract_key_follows_the_installed_registrations_version() {
        let fixture = crate::host_fixtures::Fixture::new();
        let hosts = fixture.hosts(&[&format!("../host/{}", crate::host_fixtures::MANIFEST_NAME)]);
        let installed = |version| InstalledHosts { hosts: Arc::clone(&hosts), presentation: HostPresentation::Pending, version, load_error: None };
        let path = fixture.path("work/team.yaml");
        let context = fixture.context().for_source(&path);
        let mut contracts = YamlContracts::default();
        let mut key = |hosts: Option<&InstalledHosts>| contracts.key("kind: roster\n", &path, &context, 1, None, hosts).expect("loads");

        let (none, first, again, second) = (key(None), key(Some(&installed(1))), key(Some(&installed(1))), key(Some(&installed(2))));
        assert_ne!(none, first);
        assert_eq!(first, again);
        assert_ne!(first, second);
    }

    /// A file or folder reported while a contract is prepared that could
    /// move what its search selected leaves the result stale.
    #[test]
    fn a_report_that_moves_a_search_during_a_preparation_leaves_its_result_stale() {
        for report in ["lib/types.yaml", "lib", "unrelated.yaml"] {
            let dir = tempfile::tempdir().unwrap();
            let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
            std::fs::create_dir_all(root.join("work/lib/deep")).unwrap();
            let library = "kind: schema\ntypes:\n  box: string\n";
            std::fs::write(root.join("work/lib/deep/types.yaml"), library).unwrap();
            let path = root.join("work/data.yaml");
            let context = FileResolutionContext::from_snapshot(root.join("work"), None, Default::default()).for_source(&path);
            let sources = SourceBuffers::default();
            let mut contracts = YamlContracts::default();
            let text = "$schema:\n  solo: \"box@%types.yaml\"\nsolo: x\n";
            let job = contracts.begin(&path, text.into(), 1, &context, None, None, &[], &sources).expect("a job");
            let prepared = job.run();
            assert!(prepared.contract.is_ok(), "{:?}", prepared.contract.as_ref().err());

            std::fs::write(root.join("work/lib/types.yaml"), library).unwrap();
            let outside = report.starts_with("unrelated");
            let reported = if outside { root.join(report) } else { root.join("work").join(report) };
            contracts.invalidate_paths(&[reported], &sources);
            assert_eq!(contracts.install(prepared), outside, "{report}");
        }
    }
}
