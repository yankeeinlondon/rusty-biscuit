//! The Darkmatter semantic overlay (Layer 2).
//!
//! Where the substrate ([`crate::graph`]) sees plain Markdown, the overlay sees
//! frontmatter *meaning*: a position-aware [`FrontmatterAst`] and the layered
//! effective schema assembled for the document. [`OverlayState`] owns the
//! cross-request state the design's FrontmatterAst policy needs — a per-document
//! last-good tree (so completion/hover survive a mid-keystroke YAML error), a
//! per-document effective-schema cache (so the jsonschema compile is paid once
//! per edit, not once per request), and the trigger-registry cache
//! ([`registry`]), which serves each document's triggers from memory until a
//! watched change, save, rescan, or configuration change invalidates them.
//!
//! A [`DocumentOverlay`] is the per-request snapshot handed to providers through
//! [`DocumentContext`](crate::providers::DocumentContext). Event-template
//! identity survives a missing or malformed envelope, so authoring providers
//! can use the passive catalog parser without entering document composition.

pub mod analysis;
pub mod collections;
pub mod directives;
pub mod doc_links;
pub mod error_codes;
pub mod event_views;
pub mod expressions;
pub mod frontmatter;
pub mod hosts;
pub(crate) mod properties;
pub mod named_types;
pub mod references;
pub mod registry;
pub mod schema;
pub(crate) mod sequence_states;
pub mod shell;
pub mod suggestions;
pub mod yaml_document;
mod yaml_contract;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use biscuit_hash::xx_hash_bytes;

use crate::context::DocumentResolution;
use crate::request_timing::{RequestTimings, Stage};
use crate::validation_timing;
use crate::work_counters;
use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::file_resolution_context_identity;
use simplified_schema::triggers::InvalidTriggerFinding;
use simplified_schema::roots::{SchemaRootKind, SchemaRootState, SchemaRoots};
use simplified_schema::{
    SchemaError, SchemaSourceId, StandaloneSchemaDocument, ValidationStage, StandaloneSchemaEnvelope,
    LocatedDefinitionFailure, SuggestionLintProblem, locate_standalone_definition_failure,
    parse_selected_standalone_schema_document, parse_standalone_schema_document,
};
use simplified_schema::resolve::{buffers, observed};
use simplified_schema::resolve::presentation::with_legacy_sharing;
use lsp_types::Uri;

use crate::config::DmlsConfig;

pub use frontmatter::{
    FmEntry, FmEntryRole, FmPathSegment, FmScalarStyle, FmValueKind, FrontmatterAst,
    YamlParseError, format_dotted,
};
pub use analysis::FrontmatterAnalysis;
pub use yaml_document::{YamlDocumentOutcome, YamlDocumentOverlay};
pub use named_types::NamedTypeCatalog;
pub use references::{
    PREVIEW_LINES, SchemaReferenceFact, SchemaReferenceFacts, SchemaTargetPreview, SchemaTargetVerdict,
};
pub use registry::{RegistrySummary, RootFileClass};
pub use schema::{
    FrontmatterSchemaValue, MetaSchemaKind, SchemaAuthoringState, SchemaBundle,
};

/// The outcome of assembling a document's effective schema.
#[derive(Clone)]
pub enum SchemaOutcome {
    /// Assembly succeeded: `Some` when the document has a frontmatter map,
    /// `None` when it has none.
    Ready(Option<Arc<SchemaBundle>>),
    /// Assembly failed — carried so a `dm.schema.prepare` /
    /// `dm.schema.invalid_schema_shape` diagnostic can be ranged.
    Failed(Arc<SchemaError>),
}

/// Suggestion-lint state for the current document.
///
/// Carries invalid `suggest(...)` candidate problems with document-relative byte
/// spans so the diagnostics module can publish `dm.schema.invalid_suggestion`
/// warnings on the exact authoring argument range. For a standalone
/// SimplifiedSchema YAML document, also carries a malformed-envelope error when
/// a recognized envelope could not be parsed.
#[derive(Clone, Debug)]
pub enum SuggestionState {
    /// The document is neither an inline-schema Markdown document nor a
    /// recognized standalone SimplifiedSchema envelope. No suggestion
    /// diagnostics apply.
    Inactive,
    /// An inline `$schema` mapping was found in Markdown frontmatter. The
    /// problems carry document-relative spans projected through YAML quoting.
    Inline(Vec<SuggestionLintProblem>),
    /// The open buffer was classified as a standalone SimplifiedSchema YAML
    /// document (pure or tagged envelope). Suggestion warnings are owned by
    /// this document, never duplicated onto consuming Markdown documents.
    Standalone {
        /// The content envelope that claimed the document.
        envelope: StandaloneSchemaEnvelope,
        /// Invalid suggestion candidates in declaration order.
        problems: Vec<SuggestionLintProblem>,
        /// A malformed recognized envelope (missing/malformed `types`,
        /// unsupported tagged-envelope keys, invalid payload).
        error: Option<Arc<SchemaError>>,
    },
    /// A YAML file in a `schemas/` root claims `kind: schema-trigger` but its
    /// envelope is malformed: the strict authoring check's error on the open
    /// buffer. Discovery skips the saved trigger and its warning is published
    /// once the file closes.
    TriggerError(Arc<SchemaError>),
    /// The open buffer's envelope loads, but discovery skipped the saved
    /// trigger (its payload failed, or the saved envelope does not load):
    /// the warning the registry publishes on that file.
    TriggerWarning(Arc<InvalidTriggerFinding>),
}

/// A definition failure inside a schema file a failed resolution names,
/// located in the text that file had when the failure was assembled.
///
/// A resolver error names such a file only by path (a referenced schema, or
/// a standalone document's payload failure folded into its message), and a
/// request may not read it; this keeps what its diagnostics need to range
/// into that file.
pub struct FileFailure {
    pub text: Arc<str>,
    pub failure: LocatedDefinitionFailure,
}

/// Each schema file a failed resolution names whose definition failure
/// could be located, keyed by the path the error names it by.
pub type FileFailures = Arc<HashMap<PathBuf, FileFailure>>;

/// The located definition failures of the schema files `error` names. Reads
/// each such file once; a file that no longer reads or holds no definition
/// failure is left out.
fn file_failures(error: &SchemaError) -> FileFailures {
    fn walk(error: &SchemaError, out: &mut HashMap<PathBuf, FileFailure>) {
        let path = match error {
            SchemaError::Aggregate { errors } => {
                errors.iter().for_each(|error| walk(error, out));
                return;
            }
            SchemaError::ReferencedSchema { path, source } => {
                walk(source, out);
                path
            }
            // The operand's target file failed: its cause names the file.
            SchemaError::CompositionReference { source, .. } | SchemaError::ComposedMember { source, .. } => {
                walk(source, out);
                return;
            }
            SchemaError::SchemaDocument { path, .. } => path,
            _ => return,
        };
        if out.contains_key(path) {
            return;
        }
        let Ok(text) = work_counters::read_to_string(path) else {
            return;
        };
        if let Some(failure) = locate_standalone_definition_failure(&text) {
            out.insert(path.clone(), FileFailure { text: Arc::from(text), failure });
        }
    }
    let mut out = HashMap::new();
    walk(error, &mut out);
    Arc::new(out)
}

/// A whole YAML document claiming `kind: schema`, `kind: yaml-schema`, or a
/// callable catalog kind, read as a standalone schema document from the copy the selected
/// definition accepted (the loaded document while none has judged it), never
/// admitted against the compiled envelope again: that definition, which a
/// checkout may have edited, alone decides its shape. `Ok(None)` for any other
/// document.
fn selected_standalone_document(
    text: &str,
    path: &Path,
    yaml: &yaml_document::YamlState,
) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    let accepted = match yaml.overlay.validation() {
        Some(validation) => validation.effective().data_copy(validation.document_json()).into_owned(),
        None => simplified_schema::yaml_documents::LoadedYamlDocument::load(text, path)
            .map(|loaded| loaded.json().clone())
            .unwrap_or_default(),
    };
    let document = parse_selected_standalone_schema_document(text, path, &accepted)?;
    Ok(document.filter(|document| document.envelope != StandaloneSchemaEnvelope::Pure))
}

/// The per-request overlay snapshot for one open document.
#[derive(Clone)]
pub struct DocumentOverlay {
    /// A template selected by the authoring trigger, retained even when its
    /// envelope is absent or malformed and no effective schema can be built.
    pub user_event_template: Option<String>,
    /// The frontmatter tree. `None` when the current buffer failed to parse and
    /// no previous good tree exists.
    pub ast: Option<Arc<FrontmatterAst>>,
    /// Whether [`ast`](Self::ast) is a stale last-good frontmatter tree (the
    /// current buffer did not parse).
    pub stale: bool,
    /// The current buffer's YAML parse error, if any.
    pub parse_error: Option<YamlParseError>,
    /// The effective schema, or the failure that prevented it.
    pub schema: SchemaOutcome,
    /// [`schema`](Self::schema)'s bundle assembled under the editor's
    /// compatibility projection, which stores only named types used at two
    /// or more authored sites: what [`presentation`](Self::presentation)
    /// shows. Completion labels, validation, and diagnostics read the bundle
    /// itself; completion's type details read this. `None` when the bundle
    /// stores no definition (the two would be equal) or the projection
    /// failed.
    pub projection: Option<Arc<SchemaBundle>>,
    /// Suggestion-lint state for `suggest(...)` candidate diagnostics.
    pub suggestions: SuggestionState,
    /// Parsed semantic schema-authoring regions and standalone state.
    pub schema_authoring: SchemaAuthoringState,
    /// The schema files the document's own explicit named-type references
    /// import, read when the overlay was assembled.
    pub named_types: Arc<NamedTypeCatalog>,
    /// The file each `$schema` string reference selects, from the text
    /// [`schema`](Self::schema) was assembled from. Empty for a document
    /// with no context and for a non-Markdown document.
    pub schema_references: Arc<SchemaReferenceFacts>,
    /// Why a standalone schema document's own named-type references do not
    /// resolve (an unknown name, contradictory reuse, or an import cycle).
    pub standalone_resolution: Option<Arc<SchemaError>>,
    /// The located definition failures of the schema files
    /// [`schema`](Self::schema)'s or
    /// [`standalone_resolution`](Self::standalone_resolution)'s failure names.
    pub file_failures: FileFailures,
    /// The shared analysis of this snapshot, the same `Arc` for every overlay
    /// built while the document's buffer and prepared schema inputs are
    /// unchanged. Its tree is [`ast`](Self::ast).
    pub analysis: Arc<FrontmatterAnalysis>,
    /// The judgment of a whole YAML document (`.yaml`, `.yml`) against the
    /// schema it selects; `None` for every other document. When set,
    /// [`ast`](Self::ast), [`schema`](Self::schema), and
    /// [`analysis`](Self::analysis) describe the whole document against that
    /// schema alone.
    pub yaml_document: Option<Arc<YamlDocumentOverlay>>,
    /// Set when the document's schema is a template (its `$schema` or a
    /// matched trigger payload holds `{{ … }}` slots); see [`SlotStatus`].
    pub slots: Option<SlotStatus>,
    /// The host the Markdown document is analyzed as, selected once when
    /// its schema was prepared; `None` for every other document and for a
    /// document with no context, which
    /// [`DocumentContext::host_view`](crate::providers::DocumentContext::host_view)
    /// serves without selection.
    pub host: Option<Arc<hosts::HostView>>,
    /// The slot worker's current observation of the document's eligible
    /// whole-value properties ([`properties`]); `None` while none is
    /// installed for this text, or the installed one is stale.
    pub properties: Option<Arc<crate::slot_jobs::PropertyView>>,
}

/// How a template schema is being served to a request.
///
/// Requests never resolve a slot: they serve the slot worker's last
/// installed snapshot ([`crate::slot_jobs`]).
#[derive(Clone, Debug)]
pub struct SlotStatus {
    /// What is served is not current: a refresh is queued or running, or
    /// something the last resolution read changed since it ran.
    pub refreshing: bool,
    /// No resolved snapshot is served (the template is pending, or its last
    /// resolution failed). [`Self::template_shape`] then offers the
    /// template's literal parts.
    pub unresolved: bool,
    /// The template's root shape, cloned with its slot constraints still in
    /// place (readers use only the literal parts), when the template is
    /// unresolved and its root is one object shape.
    pub template_shape: Option<Arc<simplified_schema::simplified::SchemaShape>>,
    /// The document layer of the unresolved template, which types expression
    /// sites (the call and member checks) while no snapshot is served; `None`
    /// when a snapshot is served or that layer has no SimplifiedSchema root.
    pub template: Option<Arc<darkmatter::markdown::schemas::DocumentTemplate>>,
}

impl DocumentOverlay {
    /// The ready schema bundle, if assembly succeeded and the document has a
    /// frontmatter map.
    pub fn bundle(&self) -> Option<&SchemaBundle> {
        match &self.schema {
            SchemaOutcome::Ready(Some(bundle)) => Some(bundle),
            _ => None,
        }
    }

    /// This overlay as hover presents it: its bundle and analysis replaced
    /// by their compatibility projections ([`Self::projection`]),
    /// and its host view by the view's
    /// ([`HostView::presentation`](hosts::HostView::presentation)), where a
    /// named type used at one authored site shows inline as it is written.
    /// Everything else is this overlay's. `None` when neither the bundle nor
    /// the host view has a projection, so hover reads this overlay.
    pub fn presentation(&self) -> Option<DocumentOverlay> {
        let projected = self
            .projection
            .as_ref()
            .filter(|_| self.bundle().is_some())
            .and_then(|bundle| Some((bundle, self.analysis.presentation(bundle)?)));
        let host = self.host.as_ref().map(hosts::HostView::presentation);
        let host_projected = matches!((&host, &self.host), (Some(projected), Some(own)) if !Arc::ptr_eq(projected, own));
        if projected.is_none() && !host_projected {
            return None;
        }
        let mut overlay = self.clone();
        if let Some((bundle, analysis)) = projected {
            overlay.schema = SchemaOutcome::Ready(Some(Arc::clone(bundle)));
            overlay.analysis = analysis;
        }
        overlay.host = host;
        Some(overlay)
    }

    /// This overlay, built by a schema-envelope path, serving the whole YAML
    /// document `yaml` too: its tree, bundle, and analysis replace the
    /// envelope path's, whose authoring state and envelope findings stay.
    fn with_yaml(mut self, yaml: &yaml_document::YamlState) -> Self {
        self.ast = yaml.ast.clone();
        self.stale = yaml.stale;
        self.schema = SchemaOutcome::Ready(yaml.bundle.clone());
        self.projection = yaml.projection.clone();
        self.analysis = Arc::clone(&yaml.analysis);
        self.host = yaml.host.clone();
        self.schema_references = Arc::clone(&yaml.schema_references);
        if !yaml.file_failures.is_empty() {
            self.file_failures = Arc::clone(&yaml.file_failures);
        }
        self.yaml_document = Some(Arc::clone(&yaml.overlay));
        self
    }

    /// The overlay of a whole YAML document that no schema-envelope path
    /// serves: definition-driven authoring of any schema-typed values, and
    /// on the root-`$schema` route the authoring of that inline contract
    /// (its suggestion lints and the files its named types import), as
    /// Markdown frontmatter's inline `$schema` has.
    fn yaml_only(yaml: &yaml_document::YamlState) -> Self {
        let schema = SchemaOutcome::Ready(yaml.bundle.clone());
        let schema_authoring = schema::frontmatter_authoring(yaml.ast.as_deref(), &schema);
        DocumentOverlay {
            user_event_template: None,
            ast: None,
            stale: false,
            parse_error: None,
            schema: SchemaOutcome::Ready(None),
            projection: None,
            suggestions: if yaml.suggestions.is_empty() {
                SuggestionState::Inactive
            } else {
                SuggestionState::Inline(yaml.suggestions.clone())
            },
            schema_authoring,
            named_types: Arc::clone(&yaml.named_types),
            schema_references: Arc::default(),
            standalone_resolution: None,
            file_failures: FileFailures::default(),
            analysis: Arc::new(FrontmatterAnalysis::detached()),
            yaml_document: None,
            slots: None,
            host: None,
            properties: None,
        }
        .with_yaml(yaml)
    }

    /// Whether the root `$schema` names the document's schema. A selected
    /// YAML kind and a matched event template hold it as declaration data.
    pub fn schema_key_is_reference(&self) -> bool {
        !self.yaml_document.as_ref().is_some_and(|yaml| yaml.kind_route()) && self.user_event_template.is_none()
    }

    /// Whether `offset` lies in the root `$schema` declaration a whole YAML
    /// document selected as its contract (never `$schema` data of a kind).
    pub fn yaml_contract_covers(&self, offset: usize) -> bool {
        self.yaml_document.is_some()
            && self.schema_key_is_reference()
            && self
                .ast
                .as_deref()
                .and_then(FrontmatterAst::schema_entry)
                .is_some_and(|entry| entry.value_span.contains(&offset))
    }

    /// Whether this overlay is a standalone schema authoring document.
    pub fn is_standalone_schema(&self) -> bool {
        matches!(self.schema_authoring, SchemaAuthoringState::Standalone { .. })
    }
}

/// Cross-request overlay caches, behind one lock.
#[derive(Default)]
pub struct OverlayState {
    inner: Mutex<OverlayCache>,
    /// The repositories the last workspace listing found below the
    /// workspace folders, whose scopes
    /// [`workspace_probes`](Self::workspace_probes) adds. A separate lock, so recording them never waits for a lookup.
    workspace_repositories: Mutex<Vec<PathBuf>>,
    /// Every document's slot snapshot, filled by the slot worker; requests
    /// only read it.
    slots: Arc<crate::slot_jobs::SlotSnapshots>,
}

#[derive(Default)]
struct OverlayCache {
    /// Last successfully-parsed frontmatter tree per document URI.
    last_good: HashMap<String, Arc<FrontmatterAst>>,
    /// Source text paired with `last_good`; schema matching must use this text
    /// while the current YAML is malformed so activation does not flap.
    last_good_text: HashMap<String, String>,
    /// Last successfully parsed standalone schema model per document URI.
    standalone_last_good: HashMap<String, Arc<StandaloneSchemaDocument>>,
    /// Each document's trigger registry, its failure state, and the
    /// diagnostic ownership changes waiting for the router to publish them.
    triggers: registry::TriggerRegistries,
    /// Cached effective schema per document URI, invalidated by content hash,
    /// configuration, trigger registry, or the document's context.
    schema: HashMap<String, CachedSchema>,
    /// Named-type resolution of each open standalone schema document,
    /// invalidated by content hash, the document's context, or a change to
    /// any file it imports.
    standalone_resolution: HashMap<String, CachedStandalone>,
    /// The current frontmatter analysis per document URI, replaced whenever
    /// any input it was built from changes.
    analysis: HashMap<String, Arc<FrontmatterAnalysis>>,
    /// Schema work shared by every document's analysis and kept across
    /// edits (see [`analysis::CrossSnapshotSchema`]).
    shared_schema: Arc<analysis::CrossSnapshotSchema>,
    /// The judgment of each open YAML document, rebuilt when its text, its
    /// context, or its prepared contract changes.
    yaml_documents: HashMap<String, yaml_document::CachedYaml>,
    /// Each open YAML document's prepared contract, by path (see
    /// [`yaml_contract`]).
    contracts: yaml_contract::YamlContracts,
    /// The registered hosts of every configuration the documents' contexts
    /// project, prepared off the dispatch thread beside the trigger
    /// registries.
    hosts: hosts::HostRegistrations,
    /// The host view of each document whose overlay carries none, by path
    /// ([`OverlayState::unframed_host`]).
    unframed_hosts: HashMap<PathBuf, CachedUnframedHost>,
    /// The schema locations each document's diagnostics read or searched
    /// themselves, beyond its cached schema
    /// ([`OverlayState::record_schema_reads`]).
    schema_reads: HashMap<String, SchemaReads>,
    /// How often a change made a document's cached schema stale. Part of the
    /// schema's cache key, so whatever is cached under that key renews too.
    input_epochs: HashMap<String, u64>,
}

/// The documents whose recorded schema inputs a change touched.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct InputOwners {
    /// By document URI.
    pub uris: BTreeSet<String>,
    /// By document path.
    pub paths: BTreeSet<PathBuf>,
    /// Whether the change reached a trigger registry or a host registration,
    /// which no record ties to the documents it serves.
    pub registries_stale: bool,
}

impl InputOwners {
    pub fn extend(&mut self, other: InputOwners) {
        self.uris.extend(other.uris);
        self.paths.extend(other.paths);
        self.registries_stale |= other.registries_stale;
    }
}

/// What is installed for a document, as counters: two equal stamps mean
/// nothing was installed for it in between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstalledStamp {
    registries: u64,
    hosts: u64,
    contracts: u64,
    presentations: u64,
    /// The slot view's generation, and whether it serves an observation,
    /// which ends at a deadline that advances no generation.
    slots: (u64, bool),
}

impl InstalledStamp {
    /// Whether nothing but a host presentation was installed between the
    /// two: diagnostics read none.
    pub fn analyzes_like(self, other: Self) -> bool {
        self == Self { presentations: self.presentations, ..other }
    }
}

/// How the file at a changed path came to differ.
#[derive(Clone, Copy)]
enum InputChange {
    /// A watched event or a save.
    Disk,
    /// An open buffer's text, or its opening or closing.
    Buffer,
}

/// Files read, with the hash of what was read, and locations probed, with
/// whether a source was there. Every path is a [`buffers::SourceBuffers::key`].
#[derive(Clone, Copy)]
struct RecordedInputs<'a> {
    deps: &'a [(PathBuf, u64)],
    probes: &'a [(PathBuf, bool)],
    /// Probes that never consult an open buffer.
    disk_probes: &'a [(PathBuf, bool)],
    /// [`keyed_roots`] of the folders recursive references searched.
    search_roots: &'a [PathBuf],
}

impl RecordedInputs<'_> {
    /// Whether `change` at `path` makes these stale.
    ///
    /// WHY a disk change at a probed location is not compared with what was
    /// recorded there: it was recorded after resolution, so a file created
    /// while resolution ran is recorded as present though the resolution
    /// never saw it.
    fn touched(self, path: &Path, change: InputChange, sources: &buffers::SourceBuffers) -> bool {
        if let Some((_, recorded)) = self.deps.iter().find(|(dep, _)| dep == path) {
            return yaml_document::source_hash(path, sources) != Some(*recorded);
        }
        match change {
            InputChange::Disk => {
                self.probes.iter().chain(self.disk_probes).any(|(probe, _)| probe.starts_with(path))
                    || found_by_search(path, self.search_roots, self.deps.iter().map(|(dep, _)| dep.as_path()))
            }
            InputChange::Buffer => self
                .probes
                .iter()
                .any(|(probe, existed)| probe == path && yaml_document::present(path, sources) != *existed),
        }
    }
}

/// Whether a recursive (`%`) schema reference that searched `roots` may now
/// select another file, given a change at `path`. Nothing records the name it
/// wanted, so a file below a root must look like a schema or share its name
/// with a file in `read`. A folder stands for everything in it, so one that is
/// above a root, holds a file in `read`, or exists below a root counts.
pub(crate) fn found_by_search<'a>(path: &Path, roots: &[PathBuf], mut read: impl Iterator<Item = &'a Path>) -> bool {
    if roots.iter().any(|root| root.starts_with(path)) {
        return true;
    }
    roots.iter().any(|root| path.starts_with(root))
        && (is_schema_source_path(path)
            || read.any(|file| file.file_name() == path.file_name() || file.starts_with(path))
            || path.is_dir())
}

/// The searched folders `roots` in the spelling a
/// [`buffers::SourceBuffers::key`] of a file below one has, or will have once
/// a missing folder is created.
pub(crate) fn keyed_roots(roots: BTreeSet<PathBuf>) -> Vec<PathBuf> {
    roots
        .into_iter()
        .map(|root| biscuit_file::canonicalize_simplified(&root).unwrap_or_else(|_| buffers::SourceBuffers::key(&root)))
        .collect()
}

/// `entries` with each path as a [`buffers::SourceBuffers::key`].
fn keyed<T>(entries: Vec<(PathBuf, T)>) -> Vec<(PathBuf, T)> {
    entries.into_iter().map(|(path, value)| (buffers::SourceBuffers::key(&path), value)).collect()
}

/// A cached [`OverlayState::unframed_host`] view, valid while its key (the
/// context and the installed registrations) is unchanged.
struct CachedUnframedHost {
    key: u64,
    view: Arc<hosts::HostView>,
}

/// A document's trigger registry that is not fresh: what
/// [`OverlayState::prepare_registry`] needs to prepare it.
#[derive(Clone)]
pub struct RegistryNeed {
    /// The document the registry belongs to.
    pub path: PathBuf,
    /// The document's context, which the registry is prepared in.
    pub context: FileResolutionContext,
    /// For a whole YAML document, what its contract is prepared from: the
    /// worker prepares it after the registry.
    pub yaml: Option<YamlNeed>,
}

/// What a YAML document's contract is prepared from: the text the need was
/// found for, and its context's generation.
#[derive(Clone)]
pub struct YamlNeed {
    /// The document's text.
    pub text: Arc<str>,
    /// [`DocumentResolution::generation`] of the document's context.
    pub generation: u64,
}

/// A skipped-trigger warning that must be published or cleared.
pub struct TriggerDiagnosticTransition {
    /// The skipped trigger file the warning is published on.
    pub path: PathBuf,
    /// The current finding, or `None` when a prior warning must clear.
    pub finding: Option<InvalidTriggerFinding>,
}

struct CachedSchema {
    key: u64,
    /// Each dependency file with the xxHash of its text at assembly time, its
    /// open buffer's when one is open. The
    /// set covers the effective schema's dependencies (imports, examples, and the
    /// referenced `$schema` file itself), the extension-baseline files (each
    /// matched extension's own path and the types it imports), the files the
    /// named-type catalog read, every schema source the resolver read (named-type
    /// and composition targets, transitively), and — for a failed assembly — the
    /// schema files its error names. A cache hit
    /// additionally requires every entry to re-hash to the same value, so editing
    /// a referenced schema file, an imported types file, a referenced example, or
    /// a configured extension baseline invalidates the bundle even when the
    /// document text and config are unchanged. Empty for documents with no such
    /// dependencies, which keeps their lookup a pure text+config check with no
    /// extra I/O.
    deps: Vec<(PathBuf, u64)>,
    /// Every location the `$schema` selections probed, with whether a file
    /// existed there at assembly. A hit also requires each to be unchanged, so
    /// creating a nearer candidate or deleting the selected one reselects.
    probes: Vec<(PathBuf, bool)>,
    /// Every location the resolver probed during assembly, with whether a
    /// file or open buffer was there, so creating a missing import refreshes.
    searched: Vec<(PathBuf, bool)>,
    /// [`keyed_roots`] of the folders its recursive references searched.
    search_roots: Vec<PathBuf>,
    outcome: SchemaOutcome,
    /// [`DocumentOverlay::projection`].
    projection: Option<Arc<SchemaBundle>>,
    /// Set until the presentation of the hosts it was assembled under is.
    awaited: Option<AwaitedPresentation>,
    named_types: Arc<NamedTypeCatalog>,
    schema_references: Arc<SchemaReferenceFacts>,
    /// Invalid `suggest(...)` candidates written on the inline `$schema`'s
    /// references, judged against the resolved targets.
    reference_suggestions: Arc<Vec<SuggestionLintProblem>>,
    file_failures: FileFailures,
    slots: Option<SlotStatus>,
    host: Option<Arc<hosts::HostView>>,
}

/// What presenting a cached schema again takes.
struct AwaitedPresentation {
    /// The [`hosts::InstalledHosts::version`] it was assembled under.
    hosts: u64,
    /// `None` when only its host view has a presentation.
    assembly: Option<Box<ProjectionAssembly>>,
}

/// The inputs a [`DocumentOverlay::projection`] was assembled from.
struct ProjectionAssembly {
    path: PathBuf,
    text: String,
    config: DmlsConfig,
    workspace_roots: Vec<PathBuf>,
    registry: Option<simplified_schema::triggers::TriggerRegistry>,
    context: FileResolutionContext,
    session: Option<Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
    /// The texts the schema read and the files it selected.
    sources: buffers::SourceBuffers,
}

impl ProjectionAssembly {
    /// The projection under `hosts`. Reads nothing the schema did not.
    fn assemble(&self, hosts: &Arc<darkmatter::config::registration::RegisteredHosts>) -> Option<Arc<SchemaBundle>> {
        let slots = self.session.as_ref().map_or(schema::SlotUse::None, schema::SlotUse::Pins);
        over_retained_reads(&self.sources, || {
            with_legacy_sharing(|| {
                schema::assemble(
                    &self.path,
                    &self.text,
                    &self.config,
                    &self.workspace_roots,
                    self.registry.clone(),
                    Some(hosts),
                    &self.context,
                    slots,
                )
            })
        })
        .ok()
        .flatten()
        .map(Arc::new)
    }
}

/// Runs `resolve` over the schema texts in `sources` alone: a read of any
/// other file fails, so a projection never describes bytes its diagnostics
/// did not judge.
fn over_retained_reads<T>(sources: &buffers::SourceBuffers, resolve: impl FnOnce() -> T) -> T {
    let retained = sources.clone();
    let guard: buffers::ReadGuard = std::rc::Rc::new(move |path| retained.get(path).is_some());
    buffers::with(sources, || buffers::guarded(guard, resolve))
}

impl CachedSchema {
    /// Presents the schema and its host again, if the presentation it waits
    /// for is installed.
    fn present(&mut self, installed: &hosts::InstalledHosts) {
        let Some(awaited) = self.awaited.as_ref().filter(|awaited| awaited.hosts == installed.version) else { return };
        match &installed.presentation {
            hosts::HostPresentation::Pending => return,
            hosts::HostPresentation::Ready(presented) => {
                if let Some(projection) = awaited.assembly.as_ref().and_then(|assembly| assembly.assemble(presented)) {
                    self.projection = Some(projection);
                }
                self.host = self.host.as_ref().map(|host| host.presented_by(installed));
            }
            hosts::HostPresentation::Failed => {}
        }
        self.awaited = None;
    }

    /// Whether `overlay` was built from this schema.
    fn serves(&self, overlay: &DocumentOverlay) -> bool {
        match (&self.outcome, &overlay.schema) {
            (SchemaOutcome::Ready(Some(own)), SchemaOutcome::Ready(Some(served))) => Arc::ptr_eq(own, served),
            (SchemaOutcome::Failed(own), SchemaOutcome::Failed(served)) => Arc::ptr_eq(own, served),
            (SchemaOutcome::Ready(None), SchemaOutcome::Ready(None)) => true,
            _ => false,
        }
    }
}

/// What [`OverlayCache::schema_for`] assembled for a Markdown document.
struct FrontmatterSchema {
    outcome: SchemaOutcome,
    projection: Option<Arc<SchemaBundle>>,
    named_types: Arc<NamedTypeCatalog>,
    schema_references: Arc<SchemaReferenceFacts>,
    reference_suggestions: Arc<Vec<SuggestionLintProblem>>,
    file_failures: FileFailures,
    /// The cache key the outcome was assembled under, or `None` when
    /// assembly was skipped.
    key: Option<u64>,
    slots: Option<SlotStatus>,
    /// The document's selected host, chosen with the outcome; `None` with
    /// no context.
    host: Option<Arc<hosts::HostView>>,
    /// The slot worker's current observation of this text's eligible
    /// properties.
    properties: Option<Arc<crate::slot_jobs::PropertyView>>,
}

impl FrontmatterSchema {
    fn new(outcome: SchemaOutcome) -> Self {
        Self {
            outcome,
            projection: None,
            named_types: Arc::default(),
            schema_references: Arc::default(),
            reference_suggestions: Arc::default(),
            file_failures: FileFailures::default(),
            key: None,
            slots: None,
            host: None,
            properties: None,
        }
    }
}

/// One standalone schema document's named-type resolution and the files it
/// read, cached like [`CachedSchema`].
/// The schema locations a document's diagnostics read or searched.
#[derive(Default)]
struct SchemaReads {
    /// [`buffers::SourceBuffers::key`] of each file.
    locations: BTreeSet<PathBuf>,
    /// [`keyed_roots`] of the folders recursive references searched.
    search_roots: Vec<PathBuf>,
}

struct CachedStandalone {
    key: u64,
    deps: Vec<(PathBuf, u64)>,
    /// Every location resolution probed, and whether a source was there.
    probes: Vec<(PathBuf, bool)>,
    /// [`keyed_roots`] of the folders its recursive references searched.
    search_roots: Vec<PathBuf>,
    resolved: StandaloneNamedTypes,
}

/// What resolving a standalone schema document's own references produced.
#[derive(Clone, Default)]
struct StandaloneNamedTypes {
    named_types: Arc<NamedTypeCatalog>,
    error: Option<Arc<SchemaError>>,
    file_failures: FileFailures,
    /// Invalid `suggest(...)` candidates written on references, judged
    /// against the resolved targets.
    suggestions: Vec<SuggestionLintProblem>,
}

impl OverlayState {
    /// Builds the overlay for one open document, first preparing on the
    /// calling thread the trigger registry and YAML contract it needs (see
    /// [`prepare_for_document`](Self::prepare_for_document)).
    ///
    /// The entry point for a caller with no server around it (a test, a
    /// corpus check). The server never calls it: it prepares registries off
    /// its dispatch thread and builds overlays with
    /// [`for_document_timed`](Self::for_document_timed), which only looks
    /// registries up.
    ///
    /// ## Returns
    ///
    /// `None` for a document with no frontmatter block, standalone schema
    /// envelope, or matched event-template trigger. `Some` otherwise, carrying the (possibly
    /// stale) tree, the current parse error, effective schema outcome,
    /// suggestion-lint state, and semantic schema-authoring state.
    pub fn for_document(
        &self,
        uri: &Uri,
        text: &str,
        path: &Path,
        config: &DmlsConfig,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
    ) -> Option<DocumentOverlay> {
        self.prepare_for_document(text, path, workspace_roots, resolution);
        let timings = RequestTimings::untimed();
        self.for_document_timed(uri, None, text, path, config, workspace_roots, resolution, &timings)
    }

    /// Builds the overlay for one open document from the installed trigger
    /// registries, recording the schema-assembly and trigger-registry stages
    /// into the dispatched message's `timings`.
    ///
    /// Never prepares a registry or a YAML contract: a document whose
    /// registry is not fresh ([`registry_demand`](Self::registry_demand)) is
    /// served the scope's installed state (none, for a document never
    /// prepared), and a YAML document whose contract is not prepared for its
    /// declaration is [`Pending`](YamlDocumentOutcome::Pending). The server
    /// therefore builds an overlay only once what the document needs is
    /// prepared.
    ///
    /// `revision` is the client's version of the buffer, which the shared
    /// [`FrontmatterAnalysis`] is keyed on with the text: a new version starts
    /// a new analysis even when its text is unchanged. `None` (a caller with
    /// no versioned buffer) keys it on the text alone.
    #[allow(clippy::too_many_arguments)]
    pub fn for_document_timed(
        &self,
        uri: &Uri,
        revision: Option<i32>,
        text: &str,
        path: &Path,
        config: &DmlsConfig,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
        timings: &RequestTimings,
    ) -> Option<DocumentOverlay> {
        crate::work_counters::record_overlay_build();
        // A whole YAML document: a leading `---` is its document marker,
        // never a frontmatter fence.
        if is_yaml_path(path) {
            let yaml = {
                let mut cache = self.inner.lock().expect("overlay lock poisoned");
                let kinds = schema::trigger_boundary(path, workspace_roots)
                    .and_then(|_| cache.triggers.lookup_kinds(path));
                timings.time(Stage::SchemaAssembly, || {
                    cache.yaml_document(uri.as_str(), revision, text, path, resolution, kinds)
                })
            };
            // Only a claimed schema kind makes a YAML document a schema
            // document; a root `$schema` without one is the contract of the
            // document's data, as in Markdown frontmatter.
            return Some(match self.envelope_overlay(uri, text, path, workspace_roots, resolution, timings, Some(&yaml)) {
                Some(overlay) => overlay.with_yaml(&yaml),
                None => DocumentOverlay::yaml_only(&yaml),
            });
        }

        let user_event_template = self.user_event_template_prefix(text, path, workspace_roots, resolution);

        // Markdown frontmatter path.
        if let Some(parse) = FrontmatterAst::parse(text) {
            let uri_key = uri.as_str().to_string();
            let mut cache = self.inner.lock().expect("overlay lock poisoned");

            let (ast, stale, parse_error) = match parse.ast {
                Some(fresh) => {
                    let fresh = Arc::new(fresh);
                    cache.last_good_text.insert(uri_key.clone(), text.to_string());
                    (Some(fresh), false, None)
                }
                None => {
                    let previous = cache.last_good.get(&uri_key).map(Arc::clone);
                    (previous.clone(), previous.is_some(), parse.error)
                }
            };

            let schema_text = if stale {
                cache.last_good_text.get(&uri_key).map(String::as_str).unwrap_or(text)
            } else {
                text
            };
            let schema_text = schema_text.to_string();
            let FrontmatterSchema {
                outcome: schema,
                projection,
                named_types,
                schema_references,
                reference_suggestions,
                file_failures,
                key: schema_key,
                slots: slot_status,
                host,
                properties: observed_properties,
            } =
                timings.time(Stage::SchemaAssembly, || {
                    cache.schema_for(
                        &uri_key,
                        &schema_text,
                        path,
                        config,
                        workspace_roots,
                        resolution,
                        timings,
                        (uri, &self.slots),
                        user_event_template.is_some(),
                    )
                });
            let text_hash = xx_hash_bytes(text.as_bytes());
            let identity = analysis::AnalysisIdentity {
                revision,
                text_hash,
                stale,
                tree_text_hash: if stale { xx_hash_bytes(schema_text.as_bytes()) } else { text_hash },
                schema_key,
                bundle: match &schema {
                    SchemaOutcome::Ready(Some(bundle)) => Some(Arc::clone(bundle)),
                    _ => None,
                },
                named_types: Arc::clone(&named_types),
                yaml_document: false,
                template_shape: slot_status.as_ref().and_then(|status| status.template_shape.clone()),
            };
            let analysis = match cache.analysis.get(&uri_key) {
                Some(current) if current.matches(&identity) => Arc::clone(current),
                _ => {
                    let fresh = Arc::new(FrontmatterAnalysis::new(identity, ast, Arc::clone(&cache.shared_schema)));
                    cache.analysis.insert(uri_key.clone(), Arc::clone(&fresh));
                    fresh
                }
            };
            // A reused analysis keeps the tree it was built over, so entry
            // indices its caches hold address the tree every consumer reads.
            let ast = analysis.ast().cloned();
            if !stale && let Some(tree) = &ast {
                cache.last_good.insert(uri_key.clone(), Arc::clone(tree));
            }
            drop(cache);
            let mut suggestions = suggestions::inline_lints(text, ast.as_deref());
            // A stale outcome was assembled from the last-good text, whose
            // spans do not describe the current buffer.
            if let SuggestionState::Inline(problems) = &mut suggestions
                && !stale
            {
                problems.extend(reference_suggestions.iter().cloned());
            }
            let schema_authoring = schema::frontmatter_authoring(ast.as_deref(), &schema);
            return Some(DocumentOverlay {
                user_event_template,
                ast,
                stale,
                parse_error,
                schema,
                projection,
                suggestions,
                schema_authoring,
                named_types,
                schema_references,
                standalone_resolution: None,
                file_failures,
                analysis,
                yaml_document: None,
                slots: slot_status,
                host,
                properties: observed_properties.filter(|_| !stale),
            });
        }

        if let Some(prefix) = user_event_template {
            return Some(DocumentOverlay {
                user_event_template: Some(prefix),
                ast: None,
                stale: false,
                parse_error: None,
                schema: SchemaOutcome::Ready(None),
                projection: None,
                suggestions: SuggestionState::Inactive,
                schema_authoring: SchemaAuthoringState::Inactive,
                named_types: Arc::default(),
                schema_references: Arc::default(),
                standalone_resolution: None,
                file_failures: FileFailures::default(),
                analysis: Arc::new(FrontmatterAnalysis::detached()),
                yaml_document: None,
                slots: None,
                host: None,
                properties: None,
            });
        }

        // A Markdown body is prose, never a schema envelope: reading it as one
        // would let a column-zero `$schema:` inside a fenced example claim the
        // whole page.
        if crate::graph::is_markdown_path(path) {
            return None;
        }
        self.envelope_overlay(uri, text, path, workspace_roots, resolution, timings, None)
    }

    fn user_event_template_prefix(
        &self,
        text: &str,
        path: &Path,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
    ) -> Option<String> {
        darkmatter::user_events::authoring::template_prefix(path)?;
        schema::trigger_boundary(path, workspace_roots)?;
        let context = resolution.context().ok()?;
        let installed = match self.inner.lock().expect("overlay lock poisoned").triggers.lookup(path) {
            Ok(Some(installed)) => installed,
            _ => return None,
        };
        let markdown = darkmatter::markdown::Markdown::from(text)
            .with_source(darkmatter::markdown::compose::ComposeSource::File(path.to_path_buf()));
        darkmatter::markdown::schemas::DarkmatterSchemas::new(context.clone())
            .with_trigger_registry(installed.registry).user_event_template_prefix(&markdown)
    }

    /// The overlay of a schema-trigger or standalone SimplifiedSchema
    /// envelope document, or `None` for any other buffer.
    ///
    /// `yaml` is the judgment of a whole YAML document. Such a document is
    /// a schema document only by its claimed `kind` (`schema`, `yaml-schema`,
    /// a callable catalog's `expression-schema` / `mutation-schema`, or a
    /// `schema-trigger` in a `schemas/` folder), and the definition
    /// that kind selected is the only judge of its shape: the document is
    /// read without the compiled envelope's admission
    /// ([`selected_standalone_document`]), and a trigger envelope's strict
    /// parse yields to that judgment. A `kind` that is not a string naming
    /// the trigger envelope claims nothing, so the strict parse never sees
    /// it. A root `$schema` with no such kind is never an informal schema
    /// envelope here: its other fields are data.
    #[allow(clippy::too_many_arguments)]
    fn envelope_overlay(
        &self,
        uri: &Uri,
        text: &str,
        path: &Path,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
        timings: &RequestTimings,
        yaml: Option<&yaml_document::YamlState>,
    ) -> Option<DocumentOverlay> {
        let judged = yaml.is_some_and(|yaml| yaml.overlay.validation().is_some());
        // Trigger-schema authoring path. A claimed, malformed envelope is an
        // error and a trigger discovery skipped is a warning. Schema-root
        // YAML whose `kind` does not name the envelope, including a null or
        // non-string one, keeps its whole-document judgment alone.
        if path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "schemas")
            && is_yaml_path(path)
            && simplified_schema::triggers::claims_trigger_envelope(text)
        {
            match simplified_schema::triggers::parse_trigger_envelope_from_str(text) {
                Err(error) if !judged => {
                    return Some(DocumentOverlay {
                        user_event_template: None,
                        ast: None,
                        stale: false,
                        parse_error: None,
                        schema: SchemaOutcome::Ready(None),
                        projection: None,
                        suggestions: SuggestionState::TriggerError(Arc::new(error)),
                        schema_authoring: SchemaAuthoringState::Inactive,
                        named_types: Arc::default(),
                        schema_references: Arc::default(),
                        standalone_resolution: None,
                        file_failures: FileFailures::default(),
                        analysis: Arc::new(FrontmatterAnalysis::detached()),
                        yaml_document: None,
                        slots: None,
                        host: None,
                        properties: None,
                    });
                }
                // The selected definition's report owns the shape of a
                // document it judged; the strict parse Markdown trigger
                // discovery uses is not a second verdict on it.
                Err(_) => {}
                Ok(Some(_)) => {
                    let cache = self.inner.lock().expect("overlay lock poisoned");
                    if resolution.context().is_ok() {
                        // A root I/O failure reaches the documents it governs
                        // through `schema_for`; this envelope's own load error
                        // is read below.
                        let _ = timings.time(Stage::TriggerRegistry, || {
                            cache.trigger_registry(path, workspace_roots)
                        });
                    }
                    if let Some(finding) = cache.triggers.finding_for(path) {
                        return Some(DocumentOverlay {
                            user_event_template: None,
                            ast: None,
                            stale: false,
                            parse_error: None,
                            schema: SchemaOutcome::Ready(None),
                            projection: None,
                            suggestions: SuggestionState::TriggerWarning(Arc::new(finding.clone())),
                            schema_authoring: SchemaAuthoringState::Inactive,
                            named_types: Arc::default(),
                            schema_references: Arc::default(),
                            standalone_resolution: None,
                            file_failures: FileFailures::default(),
                            analysis: Arc::new(FrontmatterAnalysis::detached()),
                            yaml_document: None,
                            slots: None,
                            host: None,
                            properties: None,
                        });
                    }
                }
                Ok(None) => {}
            }
        }

        // Standalone SimplifiedSchema YAML envelope path. A lexical content
        // claim keeps the last-good semantic model alive through malformed
        // edits; the current parse result always owns diagnostics.
        let claim = schema::standalone_envelope_claim(text);
        // A callable catalog's loader or catalog judgment already owns the
        // located error, including the earlier declaration of a conflict.
        let reports_own_error = !(claim.is_some_and(StandaloneSchemaEnvelope::is_callable_catalog)
            && yaml.is_some_and(|yaml| match &yaml.overlay.outcome {
                YamlDocumentOutcome::LoadFailed(_) => true,
                YamlDocumentOutcome::Failed(error) => matches!(&**error, SchemaError::CallableCatalog { .. }),
                _ => false,
            }));
        let parsed = match yaml {
            Some(yaml) => {
                if !claim.is_some_and(|envelope| envelope != StandaloneSchemaEnvelope::Pure) {
                    return None;
                }
                selected_standalone_document(text, path, yaml)
            }
            None => parse_standalone_schema_document(text, path),
        };
        match parsed {
            Ok(Some(document)) => {
                let envelope = document.envelope;
                let mut problems = document.suggestion_lints.clone();
                let model = Arc::new(document);
                let mut cache = self.inner.lock().expect("overlay lock poisoned");
                cache
                    .standalone_last_good
                    .insert(uri.as_str().to_string(), Arc::clone(&model));
                // A YAML document's resolution is prepared with its contract,
                // off the dispatch thread.
                let resolved = if is_yaml_path(path) {
                    cache.prepared_standalone(path, text, workspace_roots, resolution)
                } else {
                    timings.time(Stage::SchemaAssembly, || {
                        cache.standalone_named_types(uri.as_str(), text, &model, workspace_roots, resolution)
                    })
                };
                problems.extend(resolved.suggestions.iter().cloned());
                return Some(DocumentOverlay {
                    user_event_template: None,
                    ast: None,
                    stale: false,
                    parse_error: None,
                    schema: SchemaOutcome::Ready(None),
                    projection: None,
                    suggestions: SuggestionState::Standalone {
                        envelope,
                        problems,
                        error: None,
                    },
                    schema_authoring: SchemaAuthoringState::Standalone {
                        envelope,
                        model: Some(model),
                        stale: false,
                        error: None,
                    },
                    named_types: resolved.named_types,
                    schema_references: Arc::default(),
                    standalone_resolution: resolved.error,
                    file_failures: resolved.file_failures,
                    analysis: Arc::new(FrontmatterAnalysis::detached()),
                    yaml_document: None,
                    slots: None,
                    host: None,
                    properties: None,
                });
            }
            Ok(None) if claim.is_none() => {}
            result => {
                let envelope = claim?;
                let error = match result {
                    Err(error) => Arc::new(error),
                    Ok(None) => {
                        // The claim is lexical and the parser is authoritative.
                        // When the buffer is well-formed YAML the parser has
                        // simply declined it, so the claim over-reached: an
                        // ordinary document stays inert rather than inheriting
                        // an envelope's diagnostics. Only genuinely malformed
                        // text — the mid-edit case the claim exists to serve —
                        // keeps the last-good model alive.
                        let Err(malformed) =
                            serde_yaml_ng::from_str::<serde_yaml_ng::Value>(text)
                        else {
                            return None;
                        };
                        Arc::new(SchemaError::SchemaDocument {
                            path: path.to_path_buf(),
                            message: malformed.to_string(),
                            source: None,
                            span: None,
                            parser_message: None,
                        })
                    }
                    Ok(Some(_)) => unreachable!("handled above"),
                };
                let cache = self.inner.lock().expect("overlay lock poisoned");
                let model = cache.standalone_last_good.get(uri.as_str()).map(Arc::clone);
                let stale = model.is_some();
                return Some(DocumentOverlay {
                    user_event_template: None,
                    ast: None,
                    stale: false,
                    parse_error: None,
                    schema: SchemaOutcome::Ready(None),
                    projection: None,
                    suggestions: SuggestionState::Standalone {
                        envelope,
                        problems: Vec::new(),
                        error: reports_own_error.then(|| Arc::clone(&error)),
                    },
                    schema_authoring: SchemaAuthoringState::Standalone {
                        envelope,
                        model,
                        stale,
                        error: Some(error),
                    },
                    named_types: Arc::default(),
                    schema_references: Arc::default(),
                    standalone_resolution: None,
                    file_failures: FileFailures::default(),
                    analysis: Arc::new(FrontmatterAnalysis::detached()),
                    yaml_document: None,
                    slots: None,
                    host: None,
                    properties: None,
                });
            }
        }

        None
    }

    /// `overlay`, the one last built for the document at `path`, as the host
    /// presentations installed since show it. Assembles no schema anew,
    /// prepares no contract, and reads nothing from disk.
    ///
    /// Its analysis stays the same one, so an event a diagnostic of it
    /// reported is still found there.
    ///
    /// ## Returns
    ///
    /// `None` when what it was built from is no longer cached, so it must be
    /// built again.
    #[allow(clippy::too_many_arguments)]
    pub fn present_again(
        &self,
        uri: &Uri,
        revision: Option<i32>,
        text: &str,
        path: &Path,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
        overlay: &Arc<DocumentOverlay>,
    ) -> Option<Arc<DocumentOverlay>> {
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        let (projection, host) = match &overlay.yaml_document {
            Some(judged) => {
                let kinds =
                    schema::trigger_boundary(path, workspace_roots).and_then(|_| cache.triggers.lookup_kinds(path));
                let yaml = cache.yaml_document(uri.as_str(), revision, text, path, resolution, kinds);
                if !Arc::ptr_eq(&yaml.overlay, judged) {
                    return None;
                }
                (yaml.projection, yaml.host)
            }
            // Nothing in it comes from a registered host.
            None if overlay.host.is_none() => return Some(Arc::clone(overlay)),
            None => {
                let installed = cache.hosts.lookup(resolution.context().ok()?)?;
                let cached = cache.schema.get_mut(uri.as_str()).filter(|cached| cached.serves(overlay))?;
                cached.present(&installed);
                (cached.projection.clone(), cached.host.clone())
            }
        };
        Some(Arc::new(DocumentOverlay { projection, host, ..DocumentOverlay::clone(overlay) }))
    }

    /// Drops a closed document's cached state.
    pub fn forget(&self, uri: &Uri) {
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        cache.last_good.remove(uri.as_str());
        cache.last_good_text.remove(uri.as_str());
        cache.standalone_last_good.remove(uri.as_str());
        cache.schema.remove(uri.as_str());
        cache.standalone_resolution.remove(uri.as_str());
        cache.analysis.remove(uri.as_str());
        cache.yaml_documents.remove(uri.as_str());
        cache.schema_reads.remove(uri.as_str());
        cache.input_epochs.remove(uri.as_str());
        if let Some(path) = crate::workspace::uri_to_file_path(uri) {
            cache.unframed_hosts.remove(&path);
            cache.contracts.forget(&path);
            self.slots.forget(&path);
        }
    }

    /// Every document's slot snapshot.
    pub fn slots(&self) -> &Arc<crate::slot_jobs::SlotSnapshots> {
        &self.slots
    }

    /// Records the unsaved text of the open buffer at `path` (`None` once it
    /// closes), whatever its extension, which the kind registries, schema
    /// resolution for YAML documents, and slot jobs read in place of the
    /// file; a registry that read the file with other text, or could read a
    /// new one there, goes stale.
    ///
    /// ## Returns
    ///
    /// The documents the change reaches.
    pub fn set_schema_buffer(&self, path: &Path, text: Option<&str>) -> InputOwners {
        // Every buffer, not only YAML and JSON: what a resolution depends on
        // (a `load_data` file in any format, a Markdown file `frontmatter()`
        // reads, an import of any extension) is known only once it runs.
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        let registries_stale = cache.triggers.set_buffer(path, text.map(Arc::from));
        let OverlayCache { triggers, contracts, .. } = &mut *cache;
        let paths = contracts.set_buffer(path, triggers.source_buffers());
        let uris = cache.invalidate_schema_inputs(&[path.to_path_buf()], InputChange::Buffer);
        InputOwners { uris, paths, registries_stale }
    }

    /// Records schema locations the diagnostics of the document at `uri`
    /// read or searched outside its cached schema, so a change at one
    /// reaches the document.
    ///
    /// Adds to what is recorded rather than replacing it: a pass that
    /// answers from a cache observes nothing, and its earlier reads still
    /// hold.
    pub fn record_schema_reads(&self, uri: &Uri, observed: observed::Observed) {
        let observed::Observed { read, searched, search_roots, .. } = observed;
        if read.is_empty() && searched.is_empty() && search_roots.is_empty() {
            return;
        }
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        let reads = cache.schema_reads.entry(uri.as_str().to_string()).or_default();
        reads.locations.extend(read.iter().chain(&searched).map(|path| buffers::SourceBuffers::key(path)));
        for root in keyed_roots(search_roots) {
            if !reads.search_roots.contains(&root) {
                reads.search_roots.push(root);
            }
        }
    }

    /// The published warning for trigger file `path`, when a prepared
    /// registry skipped it.
    pub fn trigger_finding(&self, path: &Path) -> Option<InvalidTriggerFinding> {
        let cache = self.inner.lock().expect("overlay lock poisoned");
        cache.triggers.finding_for(path).cloned()
    }

    /// Takes skipped-trigger warning changes since the last refresh.
    pub fn take_trigger_diagnostic_transitions(&self) -> Vec<TriggerDiagnosticTransition> {
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        cache.triggers.take_transitions()
    }

    /// Marks stale every trigger registry a change at one of `paths` can
    /// affect: a watched-file event or a saved YAML file. Each known file is
    /// re-read and compared with its recorded xxHash first, so an unchanged
    /// file invalidates nothing. Every cached document schema that read or
    /// searched one of them is dropped too.
    ///
    /// ## Returns
    ///
    /// The documents the changes reach.
    pub fn invalidate_trigger_inputs(&self, paths: &[PathBuf]) -> InputOwners {
        let now = self.slots.clock().now();
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        let triggers_stale = cache.triggers.invalidate_paths(paths);
        let hosts_stale = cache.hosts.invalidate_paths(paths, now);
        let OverlayCache { triggers, contracts, .. } = &mut *cache;
        let contract_owners = contracts.invalidate_paths(paths, triggers.source_buffers());
        let uris = cache.invalidate_schema_inputs(paths, InputChange::Disk);
        InputOwners { uris, paths: contract_owners, registries_stale: triggers_stale || hosts_stale }
    }

    /// Marks every trigger registry stale: a server rescan, a configuration
    /// change, or a package-manifest change. Every cached document schema a
    /// recursive search selected is dropped too: a lookup compares the files
    /// it read, but not what the search would find now.
    pub fn invalidate_all_trigger_registries(&self) {
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        cache.triggers.invalidate_all();
        cache.hosts.invalidate_all();
        cache.contracts.invalidate_all();
        cache.invalidate_searched_schemas();
    }

    /// The folders the prepared trigger registries read from or searched,
    /// for schema-location watches.
    pub fn trigger_watch_folders(&self) -> std::collections::BTreeSet<crate::workspace::watch::WatchedFolder> {
        let cache = self.inner.lock().expect("overlay lock poisoned");
        let mut folders = cache.triggers.watch_folders();
        folders.extend(cache.contracts.watch_folders());
        folders
    }

    /// Every folder a recursive (`%`) reference searched for something now in
    /// use, for schema-location watches.
    pub fn watched_search_roots(&self) -> BTreeSet<PathBuf> {
        let mut roots = self.slots.search_roots();
        let cache = self.inner.lock().expect("overlay lock poisoned");
        roots.extend(cache.triggers.search_roots().chain(cache.hosts.search_roots()).chain(cache.contracts.search_roots()).cloned());
        let schema = cache.schema.values().map(|cached| &cached.search_roots);
        let standalone = cache.standalone_resolution.values().map(|cached| &cached.search_roots);
        let observed = cache.schema_reads.values().map(|reads| &reads.search_roots);
        roots.extend(schema.chain(standalone).chain(observed).flatten().cloned());
        roots
    }

    /// Schedules a reload, after the settle window
    /// ([`set_registration_settle`](Self::set_registration_settle)), of every
    /// host registration a change at one of `paths` can affect: a
    /// configuration file, a manifest, a file a manifest names or imports,
    /// or a folder above one. Judged by path; the reload re-reads, and an
    /// unchanged result keeps the installed registrations (and every
    /// document's selected host). Also done by
    /// [`invalidate_trigger_inputs`](Self::invalidate_trigger_inputs).
    pub fn invalidate_host_inputs(&self, paths: &[PathBuf]) {
        let now = self.slots.clock().now();
        self.inner.lock().expect("overlay lock poisoned").hosts.invalidate_paths(paths, now);
    }

    /// Marks every trigger registry and YAML contract stale, drops every
    /// cached document schema a recursive search selected, and schedules
    /// every host registration's reload after the settle window: a save on
    /// a client whose watches cannot report schema or registration inputs.
    pub fn invalidate_unwatched_inputs(&self) {
        let now = self.slots.clock().now();
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        cache.triggers.invalidate_all();
        cache.hosts.schedule_all(now);
        cache.contracts.invalidate_all();
        cache.invalidate_searched_schemas();
    }

    /// How long changed registration inputs must be quiet before they
    /// reload; zero (reload on the next preparation) unless the server sets
    /// [`hosts::REGISTRATION_SETTLE`].
    pub fn set_registration_settle(&self, settle: std::time::Duration) {
        self.inner.lock().expect("overlay lock poisoned").hosts.set_settle(settle);
    }

    /// The earliest instant a changed host registration's settle window
    /// ends, on the server's clock.
    pub fn next_host_reload(&self) -> Option<std::time::Instant> {
        self.inner.lock().expect("overlay lock poisoned").hosts.next_deadline()
    }

    /// Marks due every host registration whose settle window has ended.
    ///
    /// ## Returns
    ///
    /// Whether any became due since the last call (here or in a
    /// preparation), so the server queues the reloads.
    pub fn take_due_host_reloads(&self) -> bool {
        let now = self.slots.clock().now();
        self.inner.lock().expect("overlay lock poisoned").hosts.take_expired(now)
    }

    /// Marks every host registration stale. Also done by
    /// [`invalidate_all_trigger_registries`](Self::invalidate_all_trigger_registries).
    pub fn invalidate_all_hosts(&self) {
        self.inner.lock().expect("overlay lock poisoned").hosts.invalidate_all();
    }

    /// The folders the installed host registrations read from or searched
    /// (configuration files, manifests, members, imports, and a refused
    /// entry's candidate manifests), for registration watches. A lookup only.
    pub fn host_watch_folders(&self) -> std::collections::BTreeSet<crate::workspace::watch::WatchedFolder> {
        self.inner.lock().expect("overlay lock poisoned").hosts.watch_folders()
    }

    /// Every file the installed host registrations read or searched for.
    pub fn host_dependencies(&self) -> std::collections::BTreeSet<PathBuf> {
        self.inner.lock().expect("overlay lock poisoned").hosts.dependencies()
    }

    /// Each repository's `HEAD` and the branch ref it names, which the
    /// installed registrations depend on and which are watched by path.
    pub fn host_head_paths(&self) -> std::collections::BTreeSet<PathBuf> {
        self.inner.lock().expect("overlay lock poisoned").hosts.head_paths()
    }

    /// The configuration-level registration warnings (refused entries and
    /// same-host conflicts) of every installed configuration, each distinct
    /// record once. The server publishes each on the file it names.
    pub fn host_registration_diagnostics(&self) -> Vec<darkmatter::config::registration::RegistrationDiagnostic> {
        self.inner.lock().expect("overlay lock poisoned").hosts.diagnostics()
    }

    /// Advances whenever an install changes any configuration's
    /// registrations, so the server can refresh every open document once.
    pub fn hosts_generation(&self) -> u64 {
        self.inner.lock().expect("overlay lock poisoned").hosts.generation()
    }

    /// The stamp of what background preparation has installed that an
    /// overlay of the document at `path` reads. A lookup: it reads no
    /// source.
    pub fn installed_stamp(&self, path: &Path) -> InstalledStamp {
        let cache = self.inner.lock().expect("overlay lock poisoned");
        InstalledStamp {
            registries: cache.triggers.installs(),
            hosts: cache.hosts.generation(),
            contracts: cache.contracts.installs(),
            presentations: cache.hosts.presentation_revision(),
            slots: self.slot_stamp(path),
        }
    }

    /// `stamp`, taken before a build of the overlay of the document at
    /// `path`, as of the slot job that build demanded.
    ///
    /// WHY only this part may be taken late: slot views change on the
    /// dispatch thread alone, and the overlay already describes the demand
    /// as refreshing. Anything else may have installed while it was built.
    pub fn after_build(&self, stamp: InstalledStamp, path: &Path) -> InstalledStamp {
        InstalledStamp { slots: self.slot_stamp(path), ..stamp }
    }

    fn slot_stamp(&self, path: &Path) -> (u64, bool) {
        let view = self.slots.view(path);
        (view.generation, view.properties.is_some())
    }

    /// The session-level notices of the installed configurations' passive
    /// loads (a missing user file, a legacy policy file awaiting migration).
    pub fn host_config_notices(&self) -> std::collections::BTreeSet<hosts::ConfigNotice> {
        self.inner.lock().expect("overlay lock poisoned").hosts.notices()
    }

    /// The host a document whose overlay carries none is analyzed as: the
    /// same selection a document with frontmatter gets, over an empty
    /// frontmatter, under its configuration's installed registrations. Until
    /// those registrations are installed it is `md`; the install refreshes
    /// it. A whole YAML document gets its host from its registered kind
    /// overlay, with `md` as this body-host fallback. A lookup that never
    /// waits: cached per path until the
    /// context or the registrations change.
    ///
    /// ## Returns
    ///
    /// `None` when the document has no context.
    pub fn unframed_host(&self, path: &Path, resolution: &DocumentResolution) -> Option<Arc<hosts::HostView>> {
        let context = resolution.context().ok()?;
        if is_yaml_path(path) {
            return Some(Arc::new(hosts::HostView::md()));
        }
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        let Some(installed) = cache.hosts.lookup(context) else {
            return Some(Arc::new(hosts::HostView::md()));
        };
        let key = file_resolution_context_identity(context)
            ^ xx_hash_bytes(resolution.generation().to_string().as_bytes())
            ^ hosts_key_part(installed.version);
        if let Some(cached) = cache.unframed_hosts.get(path)
            && cached.key == key
        {
            return Some(Arc::clone(&cached.view));
        }
        let empty = serde_json::Value::Object(serde_json::Map::new());
        let view = Arc::new(hosts::HostView::select(Some(&installed), &empty, path, context));
        let entry = CachedUnframedHost { key, view: Arc::clone(&view) };
        cache.unframed_hosts.insert(path.to_path_buf(), entry);
        Some(view)
    }

    /// Loads the registered hosts of `context`'s configuration when they
    /// need a load: never loaded, or due (a settle window that has ended
    /// first becomes due). One still waiting for quiet keeps its installed
    /// view. Passive: never migrates, writes, prompts, or fetches. The
    /// overlay lock is held only to begin and to install, never across the
    /// load.
    ///
    /// ## Returns
    ///
    /// Whether the registrations are fresh afterwards; `false` when a change
    /// arrived during the load, or one is still waiting for quiet.
    pub fn prepare_hosts(&self, context: &FileResolutionContext) -> bool {
        let clock = self.slots.clock();
        let preparation = {
            let mut cache = self.inner.lock().expect("overlay lock poisoned");
            cache.hosts.expire(clock.now());
            cache.hosts.begin(context)
        };
        let Some(preparation) = preparation else {
            return true;
        };
        let prepared = preparation.run();
        self.inner.lock().expect("overlay lock poisoned").hosts.install(prepared, clock.now())
    }

    /// The presentation of each installed registration that awaits one, for
    /// [`prepare_presentation`](Self::prepare_presentation); each is handed
    /// out once. A lookup only.
    pub fn take_presentation_jobs(&self) -> Vec<hosts::PresentationJob> {
        self.inner.lock().expect("overlay lock poisoned").hosts.take_presentation_jobs()
    }

    /// Prepares and installs a registered host's presentation, unless its
    /// registrations have been replaced since it was taken. The overlay lock
    /// is held only to check and to install.
    ///
    /// ## Returns
    ///
    /// Whether it was installed.
    pub fn prepare_presentation(&self, job: hosts::PresentationJob) -> bool {
        if !self.inner.lock().expect("overlay lock poisoned").hosts.presents_installed(&job) {
            return false;
        }
        let prepared = job.run();
        self.inner.lock().expect("overlay lock poisoned").hosts.install_presentation(prepared)
    }

    /// The probe documents of the workspace scopes (see [`workspace_probes`]),
    /// from the repositories and catalogs current now: each workspace
    /// folder, each repository the last listing found below one
    /// ([`set_workspace_repositories`](Self::set_workspace_repositories)),
    /// and inside each of those the packages and package areas its
    /// repository's scope catalog lists, plus each first-level directory of
    /// a monorepo that is a package area only by the catalog's first-directory
    /// fallback and has a `schemas` folder. Their union is the set of schema
    /// roots the folders' documents apply, so preparing every probe (startup
    /// does, and again every refresh that marked them stale) classifies every
    /// root and loads its payloads.
    ///
    /// Each scope is prepared as a document named [`WORKSPACE_PROBE`] in its
    /// folder ([`prepare_workspace_probe`](Self::prepare_workspace_probe)), as
    /// a document there would be; no such file is read and no Markdown is
    /// parsed. Builds contexts, so it does I/O: the server calls it only off
    /// its dispatch thread.
    pub fn workspace_probes(
        &self,
        workspace_roots: &[PathBuf],
        contexts: &crate::context::RepositoryContexts,
    ) -> Vec<PathBuf> {
        workspace_probes(workspace_roots, &self.workspace_repositories(), contexts)
    }

    /// Prepares one of the [`workspace_probes`](Self::workspace_probes) in
    /// its folder's current context, through
    /// [`prepare_registry_held`](Self::prepare_registry_held) with `hold`,
    /// after its configuration's host registrations (so a document without
    /// frontmatter there, which never waits for them, finds them installed,
    /// and a changed manifest's warnings are published with no document
    /// open). A registry that is still fresh is not prepared again, and a
    /// folder whose context cannot be built is skipped (and reported
    /// [`Failed`](ProbeOutcome::Failed)), since its documents report the
    /// context failure.
    pub fn prepare_workspace_probe(
        &self,
        probe: &Path,
        workspace_roots: &[PathBuf],
        contexts: &crate::context::RepositoryContexts,
        hold: &dyn Fn(),
    ) -> ProbeOutcome {
        let resolution = contexts.for_document(probe);
        match resolution.context() {
            Ok(context) => {
                self.prepare_hosts(context);
                self.run_preparation(probe, workspace_roots, context, hold).0
            }
            Err(_) => ProbeOutcome::Failed,
        }
    }

    /// Records the repositories a workspace listing found
    /// ([`DiscoveryReport::repositories`](crate::workspace::DiscoveryReport::repositories)).
    ///
    /// ## Returns
    ///
    /// Whether the set changed, so the caller queues a workspace preparation.
    pub fn set_workspace_repositories(&self, mut repositories: Vec<PathBuf>) -> bool {
        repositories.sort();
        repositories.dedup();
        let mut current = self.workspace_repositories.lock().expect("repository list lock poisoned");
        let changed = *current != repositories;
        *current = repositories;
        changed
    }

    /// Adds (`present`) or removes the repository at `repository`, for a
    /// watched change inside its `.git` entry.
    ///
    /// ## Returns
    ///
    /// Whether the set changed.
    pub fn note_workspace_repository(&self, repository: &Path, present: bool) -> bool {
        let mut current = self.workspace_repositories.lock().expect("repository list lock poisoned");
        let position = current.iter().position(|known| known == repository);
        match (position, present) {
            (None, true) => {
                current.push(repository.to_path_buf());
                current.sort();
                true
            }
            (Some(index), false) => {
                current.remove(index);
                true
            }
            _ => false,
        }
    }

    fn workspace_repositories(&self) -> Vec<PathBuf> {
        self.workspace_repositories.lock().expect("repository list lock poisoned").clone()
    }

    /// The trigger registry, the host registrations, and for a whole YAML
    /// document the contract, the document at `path` with source `text`
    /// needs prepared, or `None` when it needs none or all are fresh. A
    /// lookup only: it reads nothing from disk.
    ///
    /// A document needs a registry when [`for_document_timed`](Self::for_document_timed)
    /// would look one up: it has a frontmatter block or is a YAML document,
    /// and it lies in a workspace folder and has a context. A Markdown
    /// document with frontmatter, or a YAML document, with a context needs
    /// its configuration's host registrations, inside a workspace folder or
    /// not. A YAML document with a context needs its contract prepared for
    /// its current declaration and installed registrations
    /// ([`yaml_contract`]), inside a workspace folder or not.
    ///
    /// An inventory-shaped event-template path waits even without frontmatter,
    /// so a matched authoring trigger can diagnose its missing envelope.
    /// Other documents without frontmatter use the registrations already
    /// installed for their configuration ([`unframed_host`](Self::unframed_host)).
    pub fn registry_demand(
        &self,
        text: &str,
        path: &Path,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
    ) -> Option<RegistryNeed> {
        let yaml = is_yaml_path(path);
        let has_frontmatter =
            matches!(darkmatter::markdown::extract_frontmatter_block(text), Ok(Some(_)));
        let template_candidate = darkmatter::user_events::authoring::template_prefix(path).is_some();
        if !has_frontmatter && !yaml && !template_candidate {
            return None;
        }
        let context = resolution.context().ok()?;
        let bounded = schema::trigger_boundary(path, workspace_roots).is_some();
        let now = self.slots.clock().now();
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        // Every Markdown document with frontmatter and a context selects its
        // host, inside a workspace folder or not; a YAML document's kind may
        // be a registered host's. A configuration waiting for quiet serves
        // its installed view and queues nothing.
        cache.hosts.expire(now);
        let hosts_stale = cache.hosts.needs_load(context);
        if !bounded && !yaml && !hosts_stale {
            return None;
        }
        let registry_stale = bounded && !cache.triggers.is_fresh(path, context);
        // A stale registry is prepared first, and the contract after it.
        let contract_stale = yaml && !registry_stale && {
            let kinds = if bounded { cache.triggers.lookup_kinds(path) } else { None };
            let hosts = cache.hosts.lookup(context);
            cache
                .contracts
                .key(text, path, context, resolution.generation(), kinds.as_ref(), hosts.as_ref())
                .is_some_and(|key| !cache.contracts.is_fresh(path, key))
        };
        (registry_stale || contract_stale || hosts_stale).then(|| RegistryNeed {
            path: path.to_path_buf(),
            context: context.clone(),
            yaml: yaml.then(|| YamlNeed { text: Arc::from(text), generation: resolution.generation() }),
        })
    }

    /// Prepares what `need` names: the document's configuration's host
    /// registrations and its trigger registry unless they are fresh, then a
    /// YAML document's contract unless it is fresh. Does
    /// I/O, without holding the overlay lock across it: the server calls it
    /// only off its dispatch thread.
    pub fn prepare_need(&self, need: &RegistryNeed, workspace_roots: &[PathBuf]) {
        self.prepare_hosts(&need.context);
        self.prepare_registry(&need.path, workspace_roots, &need.context);
        if let Some(yaml) = &need.yaml {
            self.prepare_yaml_contract(&need.path, yaml, workspace_roots, &need.context);
        }
    }

    /// Prepares the contract of the YAML document at `path` with the text
    /// and context `yaml` names, under the document's installed kind
    /// registry, unless it is fresh ([`yaml_contract`]). The overlay lock is
    /// held only to begin and to install.
    ///
    /// ## Returns
    ///
    /// Whether the contract is fresh afterwards; `false` when a change
    /// arrived during the preparation and touched what it read.
    pub fn prepare_yaml_contract(
        &self,
        path: &Path,
        yaml: &YamlNeed,
        workspace_roots: &[PathBuf],
        context: &FileResolutionContext,
    ) -> bool {
        let bounded = schema::trigger_boundary(path, workspace_roots).is_some();
        let job = {
            let mut cache = self.inner.lock().expect("overlay lock poisoned");
            let kinds = if bounded { cache.triggers.lookup_kinds(path) } else { None };
            // The installed registrations, loaded or not: a YAML document
            // uses whatever view is installed, without waiting on Markdown
            // trigger work.
            let hosts = cache.hosts.lookup(context);
            let Some(key) = cache.contracts.key(&yaml.text, path, context, yaml.generation, kinds.as_ref(), hosts.as_ref())
            else {
                return true;
            };
            let OverlayCache { triggers, contracts, .. } = &mut *cache;
            contracts.begin(path, Arc::clone(&yaml.text), key, context, kinds, hosts, workspace_roots, triggers.source_buffers())
        };
        let Some(job) = job else {
            return true;
        };
        let prepared = job.run();
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        cache.contracts.install(prepared)
    }

    /// Prepares the trigger registry of the document at `path` in `context`
    /// unless it is fresh. The overlay lock is held only to copy the cached
    /// root contents and to install the result, never across the scan and
    /// payload reads, so a caller that only looks registries up waits for
    /// neither. Does I/O: the server calls it only off its dispatch thread.
    ///
    /// ## Returns
    ///
    /// Whether the registry is fresh afterwards; `false` when a change
    /// arrived during the preparation and touched what it read.
    pub fn prepare_registry(
        &self,
        path: &Path,
        workspace_roots: &[PathBuf],
        context: &FileResolutionContext,
    ) -> bool {
        self.prepare_registry_held(path, workspace_roots, context, &|| {})
    }

    /// [`prepare_registry`](Self::prepare_registry), calling `hold` (a test
    /// seam) when a preparation that ran has read its inputs and before its
    /// result is installed, so a change recorded meanwhile makes it stale.
    pub fn prepare_registry_held(
        &self,
        path: &Path,
        workspace_roots: &[PathBuf],
        context: &FileResolutionContext,
        hold: &dyn Fn(),
    ) -> bool {
        self.run_preparation(path, workspace_roots, context, hold).1
    }

    /// [`prepare_registry_held`](Self::prepare_registry_held), also reporting
    /// what the preparation did.
    ///
    /// ## Returns
    ///
    /// The outcome, and whether the registry is fresh afterwards.
    fn run_preparation(
        &self,
        path: &Path,
        workspace_roots: &[PathBuf],
        context: &FileResolutionContext,
        hold: &dyn Fn(),
    ) -> (ProbeOutcome, bool) {
        let Some(boundary) = schema::trigger_boundary(path, workspace_roots) else {
            return (ProbeOutcome::Fresh, true);
        };
        let preparation = {
            let mut cache = self.inner.lock().expect("overlay lock poisoned");
            cache.triggers.begin(path, &boundary, context)
        };
        let Some(preparation) = preparation else {
            return (ProbeOutcome::Fresh, true);
        };
        let prepared = preparation.run();
        let outcome = if prepared.failed() { ProbeOutcome::Failed } else { ProbeOutcome::Prepared };
        hold();
        let mut cache = self.inner.lock().expect("overlay lock poisoned");
        (outcome, cache.triggers.install(prepared))
    }

    /// [`prepare_need`](Self::prepare_need) for what
    /// [`registry_demand`](Self::registry_demand) says the document needs,
    /// and the host presentations the server's worker would prepare.
    pub fn prepare_for_document(
        &self,
        text: &str,
        path: &Path,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
    ) {
        if let Some(need) = self.registry_demand(text, path, workspace_roots, resolution) {
            self.prepare_need(&need, workspace_roots);
        }
        for job in self.take_presentation_jobs() {
            self.prepare_presentation(job);
        }
    }

    /// The schema roots and files the prepared trigger registries searched.
    pub fn trigger_registry_summary(&self) -> RegistrySummary {
        let cache = self.inner.lock().expect("overlay lock poisoned");
        cache.triggers.summary()
    }
}

impl OverlayCache {
    /// Drops every document's cached schema that `change` at one of `paths`
    /// makes stale.
    ///
    /// ## Returns
    ///
    /// The URIs of the documents affected.
    fn invalidate_schema_inputs(&mut self, paths: &[PathBuf], change: InputChange) -> BTreeSet<String> {
        let paths: Vec<PathBuf> = paths.iter().map(|path| buffers::SourceBuffers::key(path)).collect();
        let sources = self.triggers.source_buffers();
        let touched = |inputs: RecordedInputs| paths.iter().any(|path| inputs.touched(path, change, sources));
        let schema = self.schema.iter().filter(|(_, cached)| {
            touched(RecordedInputs { deps: &cached.deps, probes: &cached.searched, disk_probes: &cached.probes, search_roots: &cached.search_roots })
        });
        let standalone = self.standalone_resolution.iter().filter(|(_, cached)| {
            touched(RecordedInputs { deps: &cached.deps, probes: &cached.probes, disk_probes: &[], search_roots: &cached.search_roots })
        });
        let observed = self.schema_reads.iter().filter(|(_, reads)| {
            paths.iter().any(|path| match change {
                InputChange::Disk => {
                    reads.locations.iter().any(|location| location.starts_with(path))
                        || found_by_search(path, &reads.search_roots, reads.locations.iter().map(PathBuf::as_path))
                }
                InputChange::Buffer => reads.locations.contains(path),
            })
        });
        let owners: BTreeSet<String> =
            schema.map(|(uri, _)| uri).chain(standalone.map(|(uri, _)| uri)).chain(observed.map(|(uri, _)| uri)).cloned().collect();
        self.drop_schemas(&owners);
        owners
    }

    /// Drops every document's cached schema that a recursive search
    /// selected.
    fn invalidate_searched_schemas(&mut self) {
        let schema = self.schema.iter().filter(|(_, cached)| !cached.search_roots.is_empty()).map(|(uri, _)| uri);
        let standalone =
            self.standalone_resolution.iter().filter(|(_, cached)| !cached.search_roots.is_empty()).map(|(uri, _)| uri);
        let observed = self.schema_reads.iter().filter(|(_, reads)| !reads.search_roots.is_empty()).map(|(uri, _)| uri);
        let owners = schema.chain(standalone).chain(observed).cloned().collect();
        self.drop_schemas(&owners);
    }

    fn drop_schemas(&mut self, owners: &BTreeSet<String>) {
        for uri in owners {
            self.schema.remove(uri);
            self.standalone_resolution.remove(uri);
            self.schema_reads.remove(uri);
            *self.input_epochs.entry(uri.clone()).or_default() += 1;
        }
    }

    /// The part of a document's schema cache keys its input epoch
    /// contributes.
    fn input_epoch_key(&self, uri: &str) -> u64 {
        let epoch = self.input_epochs.get(uri).copied().unwrap_or_default();
        xx_hash_bytes(format!("input-epoch:{epoch}").as_bytes())
    }

    /// Returns the cached schema outcome, reassembling only when the document
    /// content or the schema configuration changed.
    #[allow(clippy::too_many_arguments)]
    fn schema_for(
        &mut self,
        uri_key: &str,
        text: &str,
        path: &Path,
        config: &DmlsConfig,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
        timings: &RequestTimings,
        (uri, slots): (&Uri, &crate::slot_jobs::SlotSnapshots),
        event_template: bool,
    ) -> FrontmatterSchema {
        validation_timing::note_assembly(false);
        // A document whose context failed resolves no `$schema` reference or
        // trigger payload; its context-failure diagnostic says why.
        let Ok(context) = resolution.context() else {
            self.schema.remove(uri_key);
            return FrontmatterSchema::new(SchemaOutcome::Ready(None));
        };
        let installed_hosts = self.hosts.lookup(context);
        let registry = match timings.time(Stage::TriggerRegistry, || {
            validation_timing::part(|| {
                ValidationStage::Discover.time(|| self.trigger_registry(path, workspace_roots))
            })
        }) {
            Ok(registry) => registry,
            Err(error) => {
                self.schema.remove(uri_key);
                let schema_references =
                    Arc::new(SchemaReferenceFacts::select(text, path, Err(&error), context, false));
                return FrontmatterSchema {
                    schema_references,
                    host: Some(select_host(text, path, context, installed_hosts.as_ref())),
                    ..FrontmatterSchema::new(SchemaOutcome::Failed(error))
                };
            }
        };
        let registry_key = registry.as_ref().map_or(0, |installed| installed.version);
        let (registry, presentation_registry) = match registry {
            Some(installed) => (Some(installed.registry), installed.presentation),
            None => (None, None),
        };
        // File values, `$schema` references, schema roots, and `$path`
        // verdicts all depend on the context, so the key carries its full
        // identity (repository, `cwd`, tree root and origin, home,
        // environment, `@` roots). The generation adds a rebuilt context
        // whose package catalog changed.
        let context_key = file_resolution_context_identity(context)
            ^ xx_hash_bytes(resolution.generation().to_string().as_bytes());
        // A replaced registration installs a new version, so the document's
        // host is selected again and never served from the replaced one.
        let hosts_key = installed_hosts.as_ref().map_or(0, |installed| hosts_key_part(installed.version));
        let base_key =
            schema_cache_key(text, config) ^ registry_key ^ context_key ^ hosts_key ^ self.input_epoch_key(uri_key);
        // A template is served from the slot worker's installed snapshot, so
        // the key also carries the snapshot's state.
        let view = slots.view(path);
        let key = base_key ^ slot_key_part(view.generation);
        let sources = self.triggers.source_buffers().clone();
        if let Some(cached) = self.schema.get_mut(uri_key)
            && cached.key == key
            && yaml_document::deps_unchanged(&cached.deps, &sources)
            && probes_unchanged(&cached.probes)
            && yaml_document::probes_unchanged(&cached.searched, &sources)
        {
            if matches!(cached.outcome, SchemaOutcome::Ready(Some(_))) {
                validation_timing::note_assembly(true);
            }
            if let Some(installed) = &installed_hosts {
                cached.present(installed);
            }
            return FrontmatterSchema {
                outcome: cached.outcome.clone(),
                projection: cached.projection.clone(),
                named_types: Arc::clone(&cached.named_types),
                schema_references: Arc::clone(&cached.schema_references),
                reference_suggestions: Arc::clone(&cached.reference_suggestions),
                file_failures: Arc::clone(&cached.file_failures),
                key: Some(key),
                slots: cached.slots.clone(),
                host: cached.host.clone(),
                properties: current_properties(&view, base_key),
            };
        }
        let schema_roots: Vec<PathBuf> = registry
            .as_ref()
            .map(|registry| registry.roots.search_paths().to_vec())
            .unwrap_or_default();
        let registry_files: Vec<PathBuf> = registry
            .as_ref()
            .map(|registry| registry.dependencies().map(Path::to_path_buf).collect())
            .unwrap_or_default();
        let job_registry = registry.clone();
        let slot_use = match &view.session {
            Some(session) => schema::SlotUse::Pins(session),
            None => schema::SlotUse::None,
        };
        let registered = installed_hosts
            .as_ref()
            .map(|installed| &installed.hosts)
            .filter(|hosts| !hosts.is_empty());
        // Open buffers stand in for their files, as they do for a schema
        // document's own resolution (`standalone_named_types`).
        //
        // Hover presents the compatibility projection of the same inputs,
        // assembled with the projected registry and registrations, in the
        // same cache entry. WHY one retained-read scope around both: the
        // projection must describe the bytes diagnostics judged, so it reads
        // the texts the ordinary assembly read (a save between the two never
        // reaches it) and records no observation of its own; the ordinary
        // observations invalidate both, hashed from the texts the views were
        // built from (`read_sources`), never from a later read that a save
        // could already have changed. A template is served by replaying the
        // pinned slot values in the projection's shape.
        let projected_registry = presentation_registry.or_else(|| job_registry.clone());
        let ((assembled, projection, mut observed), read, selections) = buffers::with(&sources, || {
            buffers::with_reads_retained(|| buffers::recording_with_selections(|| {
                let (assembled, observed) = observed::collect(|| {
                    validation_timing::part(|| {
                        schema::assemble(path, text, config, workspace_roots, registry, registered, context, slot_use)
                    })
                });
                let projection = match &assembled {
                    Ok(Some(bundle)) if bundle.stores_definitions() => {
                        let hosts = installed_hosts
                            .as_ref()
                            .and_then(|installed| installed.presentation.ready())
                            .or(registered);
                        with_legacy_sharing(|| {
                            schema::assemble(
                                path, text, config, workspace_roots, projected_registry.clone(), hosts, context, slot_use,
                            )
                        })
                        .ok()
                        .flatten()
                        .map(Arc::new)
                    }
                    _ => None,
                };
                (assembled, projection, observed)
            }))
        });
        let mut read_sources = sources.clone();
        for (path, text) in read {
            read_sources.insert(&path, text);
        }
        // WHY every later reader of this document's schema references (the
        // passive template assembly, the `$schema` facts, the named-type
        // catalog, and the suggestion lint) runs under these: each must
        // describe the files and texts the assembly selected, never a
        // closer match created since.
        read_sources.insert_selections(&selections);
        let awaited = installed_hosts
            .as_ref()
            .filter(|installed| !installed.hosts.is_empty() && installed.presentation.is_pending())
            .map(|installed| AwaitedPresentation {
                hosts: installed.version,
                assembly: matches!(&assembled, Ok(Some(bundle)) if bundle.stores_definitions()).then(|| {
                    Box::new(ProjectionAssembly {
                        path: path.to_path_buf(),
                        text: text.to_string(),
                        config: config.clone(),
                        workspace_roots: workspace_roots.to_vec(),
                        registry: projected_registry,
                        context: context.clone(),
                        session: view.session.clone(),
                        sources: read_sources.clone(),
                    })
                }),
            });
        let (outcome, pins_missed, template_shape, template) = match assembled {
            Ok(bundle) => (SchemaOutcome::Ready(bundle.map(Arc::new)), false, None, None),
            Err(schema::AssemblyError { error, template }) => match crate::slot_jobs::find_unresolved(&error) {
                // No snapshot serves this template: the last resolution's
                // failure, when there is one, stays shown until a refresh
                // replaces it.
                Some(unresolved) => {
                    let shape = crate::slot_jobs::template_shape(unresolved);
                    let outcome = match &view.error {
                        Some(installed) => SchemaOutcome::Failed(Arc::clone(installed)),
                        None => SchemaOutcome::Failed(error),
                    };
                    (outcome, true, shape, template)
                }
                // The installed resolution failed: its failure is shown, and
                // the template's literal parts are still offered, read from
                // a passive assembly that evaluates nothing.
                None if crate::slot_jobs::is_slot_failure(&error) => {
                    let passive = buffers::with(&read_sources, || {
                        validation_timing::part(|| {
                            schema::assemble(path, text, config, workspace_roots, job_registry.clone(), registered, context, schema::SlotUse::None)
                        })
                    });
                    let (shape, template) = match passive {
                        Err(schema::AssemblyError { error: passive, template }) => {
                            (crate::slot_jobs::find_unresolved(&passive).and_then(crate::slot_jobs::template_shape), template)
                        }
                        Ok(_) => (None, None),
                    };
                    (SchemaOutcome::Failed(error), false, shape, template)
                }
                None => (SchemaOutcome::Failed(error), false, None, None),
            },
        };
        let templated = pins_missed
            || match &outcome {
                SchemaOutcome::Ready(Some(bundle)) => bundle.templated,
                SchemaOutcome::Failed(error) => crate::slot_jobs::is_slot_failure(error),
                SchemaOutcome::Ready(None) => false,
            };
        let mut key = key;
        // Eligible whole-value properties are observed by the slot worker
        // too, so a document whose schema is no template still gets a job.
        let mut property_sites = if event_template { Vec::new() } else { properties::sites_to_observe(text) };
        let host = select_host(text, path, context, installed_hosts.as_ref());
        let registered_sequence = host.markdown_sequence_states().is_some();
        if registered_sequence {
            property_sites.retain(|site| site.key != "sequence");
        }
        let observes_sequence = registered_sequence
            && matches!(&outcome, SchemaOutcome::Ready(Some(bundle)) if sequence_states::has_literal_source(&bundle.frontmatter_json));
        let observes = !property_sites.is_empty() || observes_sequence;
        // An additive layer whose template no pin serves was layered with no
        // suggestions: the document is valid as it is, and the slot worker
        // resolves the suggestions for the next request.
        let withheld = matches!(&outcome, SchemaOutcome::Ready(Some(bundle)) if bundle.effective.layers().withheld > 0);
        let demanded = (templated || observes || withheld)
            && slots.demand_with(path, base_key, pins_missed || withheld, observes, || crate::slot_jobs::JobInputs {
                uri: uri.clone(),
                text: text.to_string(),
                config: config.clone(),
                workspace_roots: workspace_roots.to_vec(),
                registry: job_registry,
                context: context.clone(),
                buffers: self.triggers.source_buffers().clone(),
                templated: templated || withheld,
                property_sites,
                registered_hosts: registered.cloned(),
            });
        let view = if demanded {
            let view = slots.view(path);
            key = base_key ^ slot_key_part(view.generation);
            view
        } else {
            view
        };
        let properties = current_properties(&view, base_key);
        let slot_status = templated.then(|| SlotStatus {
            refreshing: view.refreshing || demanded,
            unresolved: !matches!(outcome, SchemaOutcome::Ready(_)),
            template_shape,
            template,
        });
        let ((named_types, schema_references, reference_suggestions), selected) = buffers::with(&read_sources, || observed::collect(|| {
            if event_template {
                return (Arc::new(NamedTypeCatalog::default()), Arc::new(SchemaReferenceFacts::default()), Arc::new(Vec::new()));
            }
            let named_types = Arc::new(frontmatter_named_types(text, path, &schema_roots, context));
            let schema_references = Arc::new(SchemaReferenceFacts::select(
                text,
                path,
                Ok(&schema_roots),
                context,
                matches!(outcome, SchemaOutcome::Ready(_)),
            ));
            let reference_suggestions = Arc::new(
                FrontmatterAst::parse(text)
                    .and_then(|parse| parse.ast)
                    .and_then(|ast| suggestions::inline_schema(text, Some(&ast)))
                    .map_or_else(Vec::new, |schema| {
                        let base_dir = path.parent().unwrap_or(path);
                        suggestions::reference_lints(&schema, None, base_dir, None, &schema_roots, context)
                    }),
            );
            (named_types, schema_references, reference_suggestions)
        }));
        observed.read.extend(selected.read);
        observed.searched.extend(selected.searched);
        observed.search_roots.extend(selected.search_roots);
        let searched = observed
            .searched
            .into_iter()
            .map(|probe| {
                let present = yaml_document::present(&probe, &sources);
                (probe, present)
            })
            .collect();
        let probes = schema_references.probes();
        // The registry tracks its envelopes and payload files, and a change to
        // one installs a new registry version, so this cache does not re-read
        // them.
        let registry_files: std::collections::HashSet<&Path> =
            registry_files.iter().map(PathBuf::as_path).collect();
        let deps =
            collect_dep_hashes(&outcome, &named_types, &schema_references, &observed.read, &registry_files, &read_sources);
        let file_failures = match &outcome {
            SchemaOutcome::Failed(error) => file_failures(error),
            SchemaOutcome::Ready(_) => FileFailures::default(),
        };
        let schema = FrontmatterSchema {
            outcome,
            projection,
            named_types,
            schema_references,
            reference_suggestions,
            file_failures,
            key: Some(key),
            slots: slot_status,
            host: Some(host),
            properties,
        };
        self.schema.insert(
            uri_key.to_string(),
            CachedSchema {
                key,
                deps: keyed(deps),
                probes: keyed(probes),
                searched: keyed(searched),
                search_roots: keyed_roots(observed.search_roots),
                outcome: schema.outcome.clone(),
                projection: schema.projection.clone(),
                awaited,
                named_types: Arc::clone(&schema.named_types),
                schema_references: Arc::clone(&schema.schema_references),
                reference_suggestions: Arc::clone(&schema.reference_suggestions),
                file_failures: Arc::clone(&schema.file_failures),
                slots: schema.slots.clone(),
                host: schema.host.clone(),
            },
        );
        schema
    }

    /// Resolves a standalone schema document's own named-type references
    /// against its current buffer, cached until the text, the context, or an
    /// imported file changes.
    ///
    /// Local references read nothing; explicit references read their targets
    /// through the document's context, as resolving the saved file would,
    /// from the open buffers where one is open
    /// ([`buffers::with`]), so an unsaved edit of an imported file, or an
    /// unsaved file at a probed location, counts as that file's change.
    fn standalone_named_types(
        &mut self,
        uri_key: &str,
        text: &str,
        model: &StandaloneSchemaDocument,
        workspace_roots: &[PathBuf],
        resolution: &DocumentResolution,
    ) -> StandaloneNamedTypes {
        let Ok(context) = resolution.context() else {
            self.standalone_resolution.remove(uri_key);
            return StandaloneNamedTypes::default();
        };
        let key = xx_hash_bytes(text.as_bytes())
            ^ file_resolution_context_identity(context)
            ^ xx_hash_bytes(resolution.generation().to_string().as_bytes())
            ^ self.input_epoch_key(uri_key);
        let sources = self.triggers.source_buffers().clone();
        if let Some(cached) = self.standalone_resolution.get(uri_key)
            && cached.key == key
            && yaml_document::deps_unchanged(&cached.deps, &sources)
            && yaml_document::probes_unchanged(&cached.probes, &sources)
        {
            return cached.resolved.clone();
        }
        let ((resolved, deps), observed) = buffers::with(&sources, || {
            observed::collect(|| Self::resolve_standalone(model, workspace_roots, context))
        });
        let deps = yaml_document::hash_files(deps.iter().chain(&observed.read), &sources);
        let probes = observed
            .searched
            .into_iter()
            .map(|probe| {
                let present = yaml_document::present(&probe, &sources);
                (probe, present)
            })
            .collect();
        self.standalone_resolution.insert(
            uri_key.to_string(),
            CachedStandalone {
                key,
                deps: keyed(deps),
                probes: keyed(probes),
                search_roots: keyed_roots(observed.search_roots),
                resolved: resolved.clone(),
            },
        );
        resolved
    }

    /// [`Self::standalone_named_types`]'s resolution, with every file it
    /// read. The catalog, the check, and the suggestion lint run in one
    /// retained-read scope (joining the caller's), so each reference selects
    /// one file for all three, whatever appears on the disk meanwhile.
    fn resolve_standalone(
        model: &StandaloneSchemaDocument,
        workspace_roots: &[PathBuf],
        context: &FileResolutionContext,
    ) -> (StandaloneNamedTypes, Vec<PathBuf>) {
        buffers::with_reads_retained(|| Self::resolve_standalone_retained(model, workspace_roots, context))
    }

    fn resolve_standalone_retained(
        model: &StandaloneSchemaDocument,
        workspace_roots: &[PathBuf],
        context: &FileResolutionContext,
    ) -> (StandaloneNamedTypes, Vec<PathBuf>) {
        let path = model.path.as_path();
        // A schema file's bare-name targets use the same roots a consuming
        // document in its workspace folder would use.
        let schema_roots = if schema::trigger_boundary(path, workspace_roots).is_some() {
            SchemaRoots::for_document(&context.for_source(path))
                .map(|roots| roots.search_paths().to_vec())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let base_dir = path.parent().unwrap_or(path);
        let named_types = Arc::new(NamedTypeCatalog::standalone(
            model,
            base_dir,
            &schema_roots,
            context,
        ));
        let expanded = darkmatter::markdown::schemas::resolve::check_standalone_named_types(
            model, &schema_roots, context,
        );
        let (imports, error) = match expanded {
            Ok(imports) => (imports, None),
            Err(error) => (error_dependencies(&error), Some(Arc::new(error))),
        };
        let mut suggestions = model.schema().map_or_else(Vec::new, |schema| {
            suggestions::reference_lints(schema, model.local_types.as_ref(), base_dir, Some(path), &schema_roots, context)
        });
        if let Some(types) = &model.local_types {
            suggestions.extend(suggestions::reference_lints(
                &simplified_schema::SchemaRoot::Single(types.clone()), Some(types), base_dir, Some(path), &schema_roots, context,
            ));
        }
        let deps = imports.iter().chain(named_types.dependencies()).cloned().collect();
        let file_failures = error.as_deref().map(file_failures).unwrap_or_default();
        (StandaloneNamedTypes { named_types, error, file_failures, suggestions }, deps)
    }

    /// The document's installed trigger registry, looked up in the registry
    /// cache (never prepared). A trigger-file load error keeps the last-good
    /// registry (the file is likely mid-edit, and its own diagnostic reports
    /// the error); a schema-root I/O error is returned instead, since any
    /// registry would silently lack that root's triggers and bare names.
    fn trigger_registry(
        &self,
        path: &Path,
        workspace_roots: &[PathBuf],
    ) -> Result<Option<registry::InstalledRegistry>, Arc<SchemaError>> {
        if schema::trigger_boundary(path, workspace_roots).is_none() {
            return Ok(None);
        }
        self.triggers.lookup(path)
    }
}

/// Whether `path` names a whole YAML document: its extension is `yaml` or
/// `yml`, in any ASCII letter case. Every YAML routing decision (overlay,
/// registry demand, workspace listing, schema-root invalidation, save
/// handling) reads this one test.
pub fn is_yaml_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("yaml") || extension.eq_ignore_ascii_case("yml"))
}

/// Whether `path` is spelled as a file a `$schema` can name: YAML or JSON.
pub fn is_schema_source_path(path: &Path) -> bool {
    is_yaml_path(path)
        || path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

/// The document name a workspace scope's registry is prepared under (see
/// [`OverlayState::workspace_probes`]). Only its folder matters:
/// the registry is the one any document directly in the folder gets.
pub const WORKSPACE_PROBE: &str = ".dmls-workspace";

/// The probe documents of every workspace scope, deduplicated in this
/// order: one in each workspace folder and each listed repository inside
/// one; then, for each of those scope folders, one in each package-area and
/// package root its repository catalog lists inside it, and one in each
/// [`fallback_areas`] directory.
///
/// A scope that contains the folder (a package or repository above a
/// workspace subfolder) is the folder's own context and needs no probe of
/// its own; a catalog root outside every folder has no workspace documents.
/// What [`OverlayState::prepare_workspace_probe`] did with one probe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// Nothing to prepare: the registry was fresh, or the probe is under no
    /// trigger boundary. Nothing was read.
    Fresh,
    /// A preparation ran and its registry loaded.
    Prepared,
    /// A preparation ran and failed (a trigger or schema root did not
    /// load), or the folder's context could not be built.
    Failed,
}

fn workspace_probes(
    workspace_roots: &[PathBuf],
    repositories: &[PathBuf],
    contexts: &crate::context::RepositoryContexts,
) -> Vec<PathBuf> {
    let mut probes: Vec<PathBuf> = Vec::new();
    let mut push = |probe: PathBuf| {
        if !probes.contains(&probe) {
            probes.push(probe);
        }
    };
    let nested = repositories
        .iter()
        .filter(|repository| workspace_roots.iter().any(|root| repository.starts_with(root)));
    for root in workspace_roots.iter().chain(nested) {
        let probe = root.join(WORKSPACE_PROBE);
        let resolution = contexts.for_document(&probe);
        push(probe);
        let Some(catalog) = resolution
            .context()
            .ok()
            .and_then(FileResolutionContext::repository_scope_catalog)
        else {
            continue;
        };
        for scope in catalog.package_area_roots().iter().chain(catalog.package_roots()) {
            if scope.starts_with(root) && scope != root {
                push(scope.join(WORKSPACE_PROBE));
            }
        }
        for area in fallback_areas(catalog, root, contexts) {
            push(area.join(WORKSPACE_PROBE));
        }
    }
    probes
}

/// The first-level directories of `catalog`'s repository, inside `root`,
/// that the catalog makes a package area only by its first-directory
/// fallback (a monorepo directory no listed package or area claims) and
/// whose package-area schema root [`SchemaRoots::for_document`] searches.
///
/// Costs one listing of the repository root and, per child directory, one
/// `schemas` metadata read; a child without one is never given a context or
/// a scope, so a directory with no schema root adds no work to preparation.
/// The context, not this function, decides the area: a child whose probe
/// context names another area (or none, outside a monorepo) is skipped.
fn fallback_areas(
    catalog: &biscuit_file::RepositoryScopeCatalog,
    root: &Path,
    contexts: &crate::context::RepositoryContexts,
) -> Vec<PathBuf> {
    let repository = catalog.repository_root();
    if !repository.starts_with(root) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(repository) else {
        return Vec::new();
    };
    let mut children: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_name() != ".git")
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|child| !catalog.package_area_roots().contains(child) && !catalog.package_roots().contains(child))
        .filter(|child| std::fs::symlink_metadata(child.join("schemas")).is_ok_and(|meta| meta.is_dir()))
        .collect();
    children.sort();
    children.retain(|child| {
        let resolution = contexts.for_document(&child.join(WORKSPACE_PROBE));
        let Ok(context) = resolution.context() else {
            return false;
        };
        if context.package_area() != Some(child.as_path()) {
            return false;
        }
        // An unreadable root keeps the probe, so preparation reports it.
        SchemaRoots::for_document(context).map_or(true, |roots| {
            roots.entries().iter().any(|entry| {
                entry.kind == SchemaRootKind::PackageArea && matches!(entry.state, SchemaRootState::Searched(_))
            })
        })
    });
    children
}

/// Content-and-config identity for the schema cache: the document text plus a
/// signature of the schema configuration (extensions + strict mode).
/// `schema.slow_validation_ms` only chooses a log level, so changing it
/// keeps the cached bundle.
///
/// The config bytes are already key-order-insensitive: the tuple holds only a
/// `bool` and a `BTreeMap`, which serializes sorted.
fn schema_cache_key(text: &str, config: &DmlsConfig) -> u64 {
    let config_bytes =
        serde_json::to_vec(&(config.schema.strict, &config.schema.extensions)).unwrap_or_default();
    xx_hash_bytes(text.as_bytes()) ^ xx_hash_bytes(&config_bytes)
}

/// Reads and hashes each dependency of an assembled bundle, so a later lookup
/// can detect a content change. Covers the effective schema's dependencies
/// (imports, examples, referenced `$schema` file), the extension-baseline
/// files, the files the named-type catalog read, and each file a `$schema`
/// reference selects (so editing, deleting, or repairing it refreshes a cached
/// failure too), and each schema source the resolver `read`, which may name
/// the same file — dedup by path so each file is hashed once, from its text
/// in `sources` when it has one (an open buffer, or the text the assembly
/// read, so a save after the read invalidates the entry). The trigger envelopes and
/// payload files in `registry_files` are left out: the registry cache tracks
/// them. A failed assembly has no
/// bundle, so its edges come from the files its error names: without them a
/// fix made in an imported file would never clear the cached failure. A
/// dependency that cannot be read is omitted — `assemble` already read every
/// one, so an unreadable one is a transient race, and omitting it forces a
/// fresh assembly on the next lookup rather than trusting a stale bundle.
fn collect_dep_hashes(
    outcome: &SchemaOutcome,
    named_types: &NamedTypeCatalog,
    schema_references: &SchemaReferenceFacts,
    read: &std::collections::BTreeSet<PathBuf>,
    registry_files: &std::collections::HashSet<&Path>,
    sources: &buffers::SourceBuffers,
) -> Vec<(PathBuf, u64)> {
    let mut paths: Vec<PathBuf> = match outcome {
        SchemaOutcome::Ready(Some(bundle)) => bundle
            .effective
            .dependencies()
            .iter()
            .chain(bundle.extension_dependencies.iter())
            .cloned()
            .collect(),
        SchemaOutcome::Ready(None) => Vec::new(),
        SchemaOutcome::Failed(error) => error_dependencies(error),
    };
    paths.extend(named_types.dependencies().cloned());
    paths.extend(schema_references.selected().cloned());
    paths.extend(read.iter().cloned());
    paths.retain(|path| !registry_files.contains(path.as_path()));
    yaml_document::hash_files(paths.iter(), sources)
}

/// The schema files a resolution error names: the referenced schema that
/// failed, an imported file that is malformed or unreadable, the namespace
/// searched for an unknown name, the file defining a
/// union a reference misuses or a type a composition cannot copy, every file
/// that authored a reference, a composition operand, a copied member, or a
/// conflicting constraint, and every file holding a reference of a cycle
/// that never descends or the type it names.
fn error_dependencies(error: &SchemaError) -> Vec<PathBuf> {
    fn file(source: &SchemaSourceId, out: &mut Vec<PathBuf>) {
        if let SchemaSourceId::File(path) = source {
            out.push(path.clone());
        }
    }
    fn walk(error: &SchemaError, out: &mut Vec<PathBuf>) {
        match error {
            SchemaError::Aggregate { errors } => errors.iter().for_each(|error| walk(error, out)),
            SchemaError::ReferencedSchema { path, source } => {
                out.push(path.clone());
                walk(source, out);
            }
            SchemaError::SchemaDocument { path, .. }
            | SchemaError::Io { path, .. }
            | SchemaError::NotASchemaDocument { path, .. }
            | SchemaError::UnsupportedJsonDialect { path, .. }
            | SchemaError::InvalidJsonSchema { path, .. } => out.push(path.clone()),
            SchemaError::UnknownNamedType { namespace, site, .. } => {
                file(namespace, out);
                file(&site.source, out);
            }
            SchemaError::ConstraintConflict { site, constraints, .. } => {
                file(&site.source, out);
                constraints.iter().for_each(|participant| file(&participant.origin.source, out));
            }
            SchemaError::UnionReference { site, definition, .. }
            | SchemaError::InvalidCompositionTarget { site, definition, .. } => {
                file(&site.source, out);
                file(&definition.source, out);
            }
            SchemaError::CompositionReference { site, source, .. } | SchemaError::ComposedMember { site, source } => {
                file(&site.source, out);
                walk(source, out);
            }
            SchemaError::NonDescendingCycle { cycles } => {
                for reference in cycles.iter().flatten() {
                    file(&reference.site.source, out);
                    file(&reference.target_source, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(error, &mut out);
    out
}

/// The catalog of files a Markdown document's inline `$schema` imports by
/// explicit named-type reference. A `$schema` that is a file reference
/// authors no references of its own.
fn frontmatter_named_types(
    text: &str,
    path: &Path,
    schema_roots: &[PathBuf],
    context: &FileResolutionContext,
) -> NamedTypeCatalog {
    let markdown: darkmatter::markdown::Markdown = text.into();
    let Some(value) = markdown
        .frontmatter()
        .as_map()
        .get("$schema")
        .and_then(|value| serde_yaml_ng::to_value(value).ok())
    else {
        return NamedTypeCatalog::default();
    };
    let base_dir = path.parent().unwrap_or(path);
    NamedTypeCatalog::build_tolerant(&value, base_dir, schema_roots, context)
}

/// Whether a file exists at every probed location exactly where it did.
fn probes_unchanged(probes: &[(PathBuf, bool)]) -> bool {
    probes.iter().all(|(path, existed)| path.is_file() == *existed)
}


/// The part of a schema cache key an installed registration's version
/// contributes.
fn hosts_key_part(version: u64) -> u64 {
    xx_hash_bytes(format!("registered-hosts:{version}").as_bytes())
}

/// The host the document with source `text` at `path` is analyzed as, in its
/// own `context`, under the configuration's installed registrations.
fn select_host(
    text: &str,
    path: &Path,
    context: &FileResolutionContext,
    installed: Option<&hosts::InstalledHosts>,
) -> Arc<hosts::HostView> {
    let markdown: darkmatter::markdown::Markdown = text.into();
    let markdown = markdown.with_source(darkmatter::markdown::compose::ComposeSource::File(path.to_path_buf()));
    let frontmatter = darkmatter::markdown::schemas::frontmatter_as_json(&markdown);
    Arc::new(hosts::HostView::select(installed, &frontmatter, path, context))
}

/// The slot view's property observation when it describes the text keyed
/// `base_key` and is current.
fn current_properties(view: &crate::slot_jobs::SlotView, base_key: u64) -> Option<Arc<crate::slot_jobs::PropertyView>> {
    view.properties.clone().filter(|_| view.installed_key == Some(base_key))
}

/// The part of a schema cache key a slot snapshot's state contributes.
fn slot_key_part(generation: u64) -> u64 {
    generation.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// The slot worker's assembly of a document's schema in the job's captured
/// inputs: with `slots` resolving every template layer (a fresh session the
/// worker then installs, whose pinned snapshots requests serve), serving an
/// installed session's pins, or with no template. `registered_hosts` is the
/// value request-side assembly selects the document's host with.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_slot_templates(
    path: &Path,
    text: &str,
    config: &DmlsConfig,
    workspace_roots: &[PathBuf],
    registry: Option<simplified_schema::triggers::TriggerRegistry>,
    registered_hosts: Option<&Arc<darkmatter::config::registration::RegisteredHosts>>,
    context: &FileResolutionContext,
    slots: schema::SlotUse<'_>,
) -> Result<Option<SchemaBundle>, Arc<SchemaError>> {
    schema::assemble(path, text, config, workspace_roots, registry, registered_hosts, context, slots)
        .map_err(|failure| failure.error)
}

#[cfg(test)]
mod tests {
    use super::*;

    use simplified_schema::{SchemaSourcePath, SchemaSpanKind, SchemaRoot};

    fn uri(s: &str) -> Uri {
        s.parse().unwrap()
    }

    #[test]
    fn user_event_template_never_schedules_property_reads_or_schema_imports() {
        let template = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
        let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
        let directory = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(directory.path()).unwrap();
        std::fs::create_dir_all(root.join("schemas")).unwrap();
        std::fs::write(root.join("schemas/user-event-template.trigger.yaml"), trigger).unwrap();
        let path = root.join("user-events/interpolate/undefined-untyped/event.md");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path.parent().unwrap().join("unread.yaml"), "kind: schema\ntypes:\n  Missing: string\n").unwrap();
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let state = OverlayState::default();
        let text = template.replace(
            template.lines().find(|line| line.starts_with("title:")).unwrap(),
            r#"title: "{{ load_data('missing.yaml') }}""#,
        ).replace(
            template.lines().find(|line| line.trim_start().starts_with("name: string(required)")).unwrap(),
            "        name: 'Missing@./unread.yaml'",
        );
        assert!(!properties::sites_to_observe(&text).is_empty(), "the control must be eligible outside template authoring");
        let imports = frontmatter_named_types(&text, &path, &[root.join("schemas")], resolution.context().unwrap());
        assert_eq!(imports.externals().len(), 1, "the declaration would otherwise read the fixture schema");
        let document_uri = url::Url::from_file_path(&path).unwrap();
        let overlay = state.for_document(
            &uri(document_uri.as_str()), &text, &path, &DmlsConfig::default(),
            std::slice::from_ref(&root), &resolution,
        ).unwrap();
        assert!(overlay.bundle().is_some(), "the template declaration is envelope data");
        assert_eq!(overlay.user_event_template.as_deref(), Some("interpolate/undefined-untyped"));
        assert!(!overlay.schema_key_is_reference());
        assert!(overlay.named_types.externals().is_empty());
        assert!(overlay.schema_references.entries.is_empty());
        assert!(overlay.properties.is_none());
        assert!(overlay.slots.is_none());
        assert!(!state.slots().view(&path).refreshing, "no read job was demanded");

        let misspelled = root.join("user-events/interpolate/misspelled/event.md");
        let resolution = crate::context::test_support::resolution_in_repository(&root, &misspelled);
        let document_uri = url::Url::from_file_path(&misspelled).unwrap();
        let overlay = state.for_document(
            &uri(document_uri.as_str()), &text, &misspelled, &DmlsConfig::default(),
            std::slice::from_ref(&root), &resolution,
        ).unwrap();
        assert!(overlay.bundle().is_some(), "an invalid prefix stays on the passive authoring route");
        assert!(overlay.named_types.externals().is_empty());
        assert!(overlay.schema_references.entries.is_empty());
        assert!(!state.slots().view(&misspelled).refreshing);
    }

    /// Files below a searched folder are reported under their canonical
    /// spelling, so a linked or still missing folder is recorded under it.
    #[cfg(unix)]
    #[test]
    fn a_searched_folder_is_recorded_as_its_files_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        std::fs::create_dir(root.join("real")).unwrap();
        std::os::unix::fs::symlink(root.join("real"), root.join("link")).unwrap();
        let roots = keyed_roots(BTreeSet::from([root.join("link"), root.join("link/absent")]));
        assert_eq!(roots, [root.join("real"), root.join("real/absent")]);
        for file in ["link/types.yaml", "link/absent/types.yaml"] {
            let reported = buffers::SourceBuffers::key(&root.join(file));
            assert!(found_by_search(&reported, &roots[1..], std::iter::empty()) == file.contains("absent"));
            assert!(found_by_search(&reported, &roots, std::iter::empty()));
        }
    }

    #[test]
    fn a_yaml_path_is_recognized_in_any_ascii_letter_case_and_nothing_else_is() {
        for path in ["a.yaml", "a.yml", "a.YAML", "a.Yml", "dir/b.yAmL"] {
            assert!(is_yaml_path(Path::new(path)), "{path}");
        }
        for path in ["a.md", "a.yaml.md", "a.json", "yaml", "a.yamll", "a.ymlx", "a."] {
            assert!(!is_yaml_path(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn test_no_frontmatter_returns_none() {
        let state = OverlayState::default();
        assert!(
            state
                .for_document(
                    &uri("file:///w/doc.md"),
                    "# body only\n",
                    Path::new("/w/doc.md"),
                    &DmlsConfig::default(),
                    &[PathBuf::from("/w")],
                    &crate::context::test_support::resolution_for(Path::new("/w/doc.md")),
                )
                .is_none()
        );
    }

    /// A column-zero `$schema:` in a fenced example once made the lexical
    /// envelope claim treat the whole page as a malformed schema document.
    #[test]
    fn markdown_without_frontmatter_is_never_a_standalone_schema() {
        let state = OverlayState::default();
        for text in [
            "# Types\n\n```yaml\n$schema:\n    name: string\n```\n\nprose: more\n\n```yaml\na: 1\n---\nb: 2\n```\n",
            "$schema:\n  name: string\n",
        ] {
            let overlay = state.for_document(
                &uri("file:///w/types.md"),
                text,
                Path::new("/w/types.md"),
                &DmlsConfig::default(),
                &[PathBuf::from("/w")],
                &crate::context::test_support::resolution_for(Path::new("/w/types.md")),
            );
            assert!(overlay.is_none(), "{text:?}");
        }
    }

    #[test]
    fn local_references_record_no_external_dependency() {
        let state = OverlayState::default();
        let root = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(root.path()).unwrap();
        let cases = [
            ("doc.md", "---\n$schema:\n  title: base\n  other: 'base@this'\n  base: string\n---\n"),
            ("types.yaml", "kind: schema\ntypes:\n  title: base\n  base: string\n"),
        ];
        for (name, text) in cases {
            let path = root.join(name);
            let uri_text = url::Url::from_file_path(&path).unwrap().to_string();
            let uri_text = uri_text.as_str();
            let path_buf = path.clone();
            let path = path.as_path();
            let overlay = state
                .for_document(
                    &uri(uri_text),
                    text,
                    path,
                    &DmlsConfig::default(),
                    std::slice::from_ref(&root),
                    &crate::context::test_support::resolution_for(path),
                )
                .unwrap();
            let path = path.display();
            assert!(overlay.named_types.externals().is_empty(), "{path}");
            assert!(overlay.standalone_resolution.is_none(), "{path}");
            if name == "doc.md" {
                let bundle = overlay.bundle().expect("local references resolve");
                assert!(bundle.effective.dependencies().is_empty(), "{path}");
            }
            let cache = state.inner.lock().unwrap();
            let deps = cache
                .schema
                .get(uri_text)
                .map(|cached| cached.deps.len())
                .or_else(|| cache.standalone_resolution.get(uri_text).map(|cached| cached.deps.len()))
                // A YAML standalone schema is prepared with its contract.
                .or_else(|| cache.contracts.dependency_count(path_buf.as_path()));
            assert_eq!(deps, Some(0), "{path}: a local reference reads no file");
        }
    }

    #[test]
    fn test_fresh_parse_is_not_stale() {
        let state = OverlayState::default();
        let overlay = state
            .for_document(
                &uri("file:///w/doc.md"),
                "---\ntitle: X\n---\n\nbody\n",
                Path::new("/w/doc.md"),
                &DmlsConfig::default(),
                &[PathBuf::from("/w")],
                &crate::context::test_support::resolution_for(Path::new("/w/doc.md")),
            )
            .unwrap();
        assert!(!overlay.stale);
        assert!(overlay.ast.is_some());
        assert!(overlay.parse_error.is_none());
    }

    fn ready_bundle(overlay: &DocumentOverlay) -> Arc<SchemaBundle> {
        match &overlay.schema {
            SchemaOutcome::Ready(Some(bundle)) => Arc::clone(bundle),
            _ => panic!("expected a ready schema bundle"),
        }
    }

    #[test]
    fn schema_cache_invalidates_on_dependency_change() {
        // Editing an imported types file — with the document text and config
        // otherwise unchanged — must invalidate the cached bundle, not leave the
        // open document validating against the stale schema.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("types.yaml"), "$schema:\n  type: 'enum(a, b)'\n").unwrap();
        let doc_path = root.join("doc.md");
        let text = "---\n$schema:\n  value: type@./types.yaml\nvalue: a\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc = uri("file:///w/doc.md");
        let roots = [root.to_path_buf()];

        let first = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&doc_path))
            .unwrap();
        let bundle1 = ready_bundle(&first);
        let report1 = bundle1.effective.validate(&bundle1.frontmatter_json);
        assert!(report1.valid, "`a` is a valid enum(a, b): {:?}", report1.problems);

        // Change the imported file only.
        std::fs::write(root.join("types.yaml"), "$schema:\n  type: 'enum(x, y)'\n").unwrap();

        let second = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&doc_path))
            .unwrap();
        let bundle2 = ready_bundle(&second);
        assert!(
            !Arc::ptr_eq(&bundle1, &bundle2),
            "a dependency-content change must reassemble the bundle"
        );
        let report2 = bundle2.effective.validate(&bundle2.frontmatter_json);
        assert!(
            !report2.valid,
            "`a` is no longer a valid enum(x, y): {:?}",
            report2.problems
        );
    }

    fn property_names(overlay: &DocumentOverlay) -> Vec<String> {
        let bundle = ready_bundle(overlay);
        let mut names: Vec<String> = bundle.effective.json_schema["properties"]
            .as_object()
            .map(|properties| properties.keys().cloned().collect())
            .unwrap_or_default();
        names.retain(|name| name.starts_with("from_"));
        names.sort();
        names
    }

    /// Criterion 22: the same document text under two contexts whose `^`
    /// roots differ is assembled for each, not served from one cache entry.
    /// Both resolutions share a generation, so only the context itself can
    /// tell them apart. The document lies outside every workspace folder, so
    /// no trigger registry enters the key either.
    #[test]
    fn schema_cache_keys_on_the_package_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let package = root.join("pkg");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(root.join("shape.yaml"), "$schema:\n  from_repo: string\n").unwrap();
        std::fs::write(package.join("shape.yaml"), "$schema:\n  from_pkg: string\n").unwrap();
        let doc_path = package.join("doc.md");
        let text = "---\n$schema: ^shape.yaml\n---\n\nbody\n";
        let base = FileResolutionContext::from_snapshot(&root, None, HashMap::new())
            .with_repository_root(&root);
        let in_package = DocumentResolution::from_context(
            base.clone().with_package_root(&package).for_source(&doc_path),
        );
        let in_repository = DocumentResolution::from_context(base.for_source(&doc_path));
        let state = OverlayState::default();
        let doc = uri("file:///w/pkg/doc.md");

        let first = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &[], &in_package)
            .unwrap();
        assert_eq!(property_names(&first), ["from_pkg"]);
        let second = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &[], &in_repository)
            .unwrap();
        assert_eq!(property_names(&second), ["from_repo"], "a stale cache hit served `^` from the package");
        let third = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &[], &in_package)
            .unwrap();
        assert_eq!(property_names(&third), ["from_pkg"]);
    }

    /// Criterion 22: the same document text under two snapshots whose
    /// `SCHEMAS_DIR` differs resolves its bare-name `$schema` in each.
    #[test]
    fn schema_cache_keys_on_the_snapshot_environment() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let repo = root.join("repo");
        let (defs_a, defs_b) = (root.join("defs-a"), root.join("defs-b"));
        for defs in [&repo, &defs_a, &defs_b] {
            std::fs::create_dir_all(defs).unwrap();
        }
        std::fs::write(defs_a.join("user.yaml"), "$schema:\n  from_a: string\n").unwrap();
        std::fs::write(defs_b.join("user.yaml"), "$schema:\n  from_b: string\n").unwrap();
        let doc_path = repo.join("doc.md");
        let text = "---\n$schema: user.yaml\n---\n\nbody\n";
        let resolution = |defs: &Path| {
            let env = HashMap::from([(
                "SCHEMAS_DIR".to_string(),
                defs.to_string_lossy().into_owned(),
            )]);
            DocumentResolution::from_context(
                FileResolutionContext::from_snapshot(&repo, None, env)
                    .with_repository_root(&repo)
                    .for_source(&doc_path),
            )
        };
        let state = OverlayState::default();
        let doc = uri("file:///w/repo/doc.md");
        let roots = [repo.clone()];

        let first = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &roots, &resolution(&defs_a))
            .unwrap();
        assert_eq!(property_names(&first), ["from_a"]);
        let second = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &roots, &resolution(&defs_b))
            .unwrap();
        assert_eq!(property_names(&second), ["from_b"], "a stale cache hit served the first SCHEMAS_DIR");
    }

    #[test]
    fn schema_cache_invalidates_on_referenced_schema_file_change() {
        // A `$schema: ./schema.yaml` document depends on the referenced schema
        // file's own content. Editing that file — with the document text and
        // config unchanged — must reassemble the bundle, not leave the document
        // validating against the stale referenced schema.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("schema.yaml"), "$schema:\n  value: 'enum(a, b)'\n").unwrap();
        let doc_path = root.join("doc.md");
        let text = "---\n$schema: ./schema.yaml\nvalue: a\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc = uri("file:///w/doc.md");
        let roots = [root.to_path_buf()];

        let first = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&doc_path))
            .unwrap();
        let bundle1 = ready_bundle(&first);
        let report1 = bundle1.effective.validate(&bundle1.frontmatter_json);
        assert!(report1.valid, "`a` is a valid enum(a, b): {:?}", report1.problems);

        // Change the referenced schema file's own type only.
        std::fs::write(root.join("schema.yaml"), "$schema:\n  value: 'enum(x, y)'\n").unwrap();

        let second = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&doc_path))
            .unwrap();
        let bundle2 = ready_bundle(&second);
        assert!(
            !Arc::ptr_eq(&bundle1, &bundle2),
            "a referenced-schema-file change must reassemble the bundle"
        );
        let report2 = bundle2.effective.validate(&bundle2.frontmatter_json);
        assert!(
            !report2.valid,
            "`a` is no longer a valid enum(x, y): {:?}",
            report2.problems
        );
    }

    #[test]
    fn schema_cache_invalidates_on_terminal_file_in_a_reference_chain() {
        // `doc.md` -> `a.yaml` -> `b.yaml`: `a.yaml` is a pure redirect, so the
        // declaration the document actually validates against lives two hops
        // away. Every hop must reach `effective.dependencies()`, otherwise
        // editing the terminal file leaves the document validating against a
        // stale cached schema.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("a.yaml"), "$schema: ./b.yaml\n").unwrap();
        std::fs::write(root.join("b.yaml"), "$schema:\n  value: 'enum(a, b)'\n").unwrap();
        let doc_path = root.join("doc.md");
        let text = "---\n$schema: ./a.yaml\nvalue: a\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc = uri("file:///w/doc.md");
        let roots = [root.to_path_buf()];

        let first = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&doc_path))
            .unwrap();
        let bundle1 = ready_bundle(&first);
        let report1 = bundle1.effective.validate(&bundle1.frontmatter_json);
        assert!(report1.valid, "`a` is a valid enum(a, b): {:?}", report1.problems);
        assert!(
            bundle1
                .effective
                .dependencies()
                .iter()
                .any(|p| p.ends_with("b.yaml")),
            "the terminal hop must be a dependency edge: {:?}",
            bundle1.effective.dependencies(),
        );

        // Edit the TERMINAL file only — `a.yaml` and the document are untouched.
        std::fs::write(root.join("b.yaml"), "$schema:\n  value: 'enum(x, y)'\n").unwrap();

        let second = state
            .for_document(&doc, text, &doc_path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&doc_path))
            .unwrap();
        let bundle2 = ready_bundle(&second);
        assert!(
            !Arc::ptr_eq(&bundle1, &bundle2),
            "a terminal-hop change must reassemble the bundle"
        );
        let report2 = bundle2.effective.validate(&bundle2.frontmatter_json);
        assert!(
            !report2.valid,
            "`a` is no longer a valid enum(x, y): {:?}",
            report2.problems
        );
    }

    #[test]
    fn schema_cache_invalidates_on_extension_baseline_change() {
        // An extension baseline is merged into the baseline JSON schema before
        // the effective schema is assembled, so its dependency edges never reach
        // `effective.dependencies()`. Editing a configured extension baseline —
        // document text and config unchanged — must still reassemble the bundle
        // via `SchemaBundle::extension_dependencies`.
        use crate::config::SchemaExtensionConfig;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("ext.yaml"), "$schema:\n  provider: 'enum(a, b)'\n").unwrap();
        let doc_path = root.join("doc.md");
        // No document `$schema`: `provider` is contributed solely by the
        // extension baseline, so validation exercises the extension edge.
        let text = "---\nprovider: a\n---\n\nbody\n";

        let mut config = DmlsConfig::default();
        config.schema.extensions.insert(
            "ext".to_string(),
            SchemaExtensionConfig {
                path: PathBuf::from("ext.yaml"),
                globs: vec!["*.md".to_string()],
            },
        );

        let state = OverlayState::default();
        let doc = uri("file:///w/doc.md");
        let roots = [root.to_path_buf()];

        let first = state.for_document(&doc, text, &doc_path, &config, &roots, &crate::context::test_support::resolution_for(&doc_path)).unwrap();
        let bundle1 = ready_bundle(&first);
        let report1 = bundle1.effective.validate(&bundle1.frontmatter_json);
        assert!(report1.valid, "`a` is a valid enum(a, b): {:?}", report1.problems);

        // Change the extension baseline file's declared type only.
        std::fs::write(root.join("ext.yaml"), "$schema:\n  provider: 'enum(x, y)'\n").unwrap();

        let second = state.for_document(&doc, text, &doc_path, &config, &roots, &crate::context::test_support::resolution_for(&doc_path)).unwrap();
        let bundle2 = ready_bundle(&second);
        assert!(
            !Arc::ptr_eq(&bundle1, &bundle2),
            "an extension-baseline change must reassemble the bundle"
        );
        let report2 = bundle2.effective.validate(&bundle2.frontmatter_json);
        assert!(
            !report2.valid,
            "`a` is no longer a valid enum(x, y): {:?}",
            report2.problems
        );
    }

    #[test]
    fn schema_cache_hit_without_dependencies() {
        // The fast path: a document with no imports/examples records no dep edges,
        // so an unchanged re-request returns the very same cached bundle (Arc).
        let state = OverlayState::default();
        let doc = uri("file:///w/plain.md");
        let path = Path::new("/w/plain.md");
        let roots = [PathBuf::from("/w")];
        let text = "---\ntitle: Hi\n---\n\nbody\n";
        let first = state
            .for_document(&doc, text, path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(path))
            .unwrap();
        let second = state
            .for_document(&doc, text, path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(path))
            .unwrap();
        assert!(
            Arc::ptr_eq(&ready_bundle(&first), &ready_bundle(&second)),
            "a no-dependency document must hit the cache unchanged"
        );
    }

    #[test]
    fn test_last_good_survives_malformed_edit() {
        let state = OverlayState::default();
        let doc = uri("file:///w/doc.md");
        let path = Path::new("/w/doc.md");
        let roots = [PathBuf::from("/w")];
        // First, a good parse seeds the last-good tree.
        state
            .for_document(&doc, "---\ntitle: Good\n---\n\nbody\n", path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(path))
            .unwrap();
        // Then a hard YAML error keeps the previous tree, flagged stale, and
        // surfaces the parse error.
        let overlay = state
            .for_document(&doc, "---\nkey:\n\tbad: 1\n---\n\nbody\n", path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(path))
            .unwrap();
        assert!(overlay.stale);
        assert!(overlay.parse_error.is_some());
        let ast = overlay.ast.expect("last-good tree retained");
        assert_eq!(ast.entry_by_dotted("title").unwrap().key, "title");
    }

    #[test]
    fn standalone_pure_and_tagged_models_carry_schema_and_authored_spans() {
        for (uri_text, path, text, property) in [
            (
                "file:///w/notes.txt",
                Path::new("/w/notes.txt"),
                "$schema:\r\n  café: \"string(required)\"\r\n",
                "café",
            ),
            (
                "file:///w/types.data",
                Path::new("/w/types.data"),
                "---\nkind: schema\ntypes:\n  title: 'number(min(1))'\n...\n",
                "title",
            ),
        ] {
            let state = OverlayState::default();
            let overlay = state
                .for_document(
                    &uri(uri_text),
                    text,
                    path,
                    &DmlsConfig::default(),
                    &[PathBuf::from("/w")],
                    &crate::context::test_support::resolution_for(path),
                )
                .expect("content claims a standalone schema");
            let SchemaAuthoringState::Standalone { model: Some(model), stale, error, .. } =
                &overlay.schema_authoring
            else {
                panic!("expected a parsed standalone schema model");
            };
            assert!(!stale);
            assert!(error.is_none());
            let property_path = SchemaSourcePath::root().property(property);
            let key_span = model
                .source_map
                .spans(&property_path, SchemaSpanKind::MappingKey)
                .first()
                .expect("mapping-key span");
            assert_eq!(&text[key_span.clone()], property);
            let type_span = model
                .source_map
                .spans(&property_path, SchemaSpanKind::TypeKeyword)
                .first()
                .expect("type-keyword span");
            assert!(matches!(&text[type_span.clone()], "string" | "number"));
            assert!(matches!(model.schema(), Some(SchemaRoot::Single(_))));
        }
    }

    #[test]
    fn frontmatter_meta_schema_activation_uses_effective_property_definitions() {
        let text = concat!(
            "---\n$schema:\n",
            "  definition_value: [string, type-definition]\n",
            "  schema_value: schema\n",
            "  schema_ref: schema\n",
            "  plain: string\n",
            "  missing_value: type-definition\n",
            "definition_value: \"number(min(1))\"\n",
            "schema_value:\n  title: string(required)\n",
            "schema_ref: './missing.yaml'\n",
            "plain: type-definition\n",
            "---\nBody\n",
        );
        let state = OverlayState::default();
        let overlay = state
            .for_document(
                &uri("file:///w/doc.md"),
                text,
                Path::new("/w/doc.md"),
                &DmlsConfig::default(),
                &[PathBuf::from("/w")],
                &crate::context::test_support::resolution_for(Path::new("/w/doc.md")),
            )
            .expect("frontmatter overlay");
        let SchemaAuthoringState::Frontmatter(values) = &overlay.schema_authoring else {
            panic!("expected frontmatter semantic activation");
        };
        let kinds = |pointer: &str| {
            values
                .iter()
                .find(|value| value.pointer == pointer)
                .map(|value| value.kinds.as_slice())
        };
        assert_eq!(kinds("/$schema"), Some(&[MetaSchemaKind::Schema][..]));
        assert_eq!(
            kinds("/definition_value"),
            Some(&[MetaSchemaKind::TypeDefinition][..])
        );
        assert_eq!(kinds("/schema_value"), Some(&[MetaSchemaKind::Schema][..]));
        assert_eq!(kinds("/schema_ref"), Some(&[MetaSchemaKind::Schema][..]));
        assert!(kinds("/plain").is_none(), "key names and value text never activate");
        assert!(
            kinds("/missing_value").is_none(),
            "an effective definition without an authored value has no active region"
        );
        for value in values {
            assert!(!value.value_span.is_empty());
            assert!(value.value_span.end <= text.len());
        }
    }

    #[test]
    fn standalone_activation_is_content_based_not_path_based() {
        let state = OverlayState::default();
        let roots = [PathBuf::from("/w")];
        for (uri_text, path, text) in [
            ("file:///w/note.txt", Path::new("/w/note.txt"), "$schema:\n  title: string\n"),
            (
                "file:///w/anything.data",
                Path::new("/w/anything.data"),
                "kind: schema\ntypes:\n  title: string\n",
            ),
        ] {
            let overlay = state
                .for_document(
                    &uri(uri_text),
                    text,
                    path,
                    &DmlsConfig::default(),
                    &roots,
                    &crate::context::test_support::resolution_for(path),
                )
                .expect("content activates regardless of path");
            assert!(overlay.is_standalone_schema());
        }

        for (uri_text, path, text) in [
            (
                "file:///w/schemas/config.yaml",
                Path::new("/w/schemas/config.yaml"),
                "title: ordinary yaml\n",
            ),
            (
                "file:///w/schema.schema.yaml",
                Path::new("/w/schema.schema.yaml"),
                "name: filename alone is inert\n",
            ),
            (
                "file:///w/raw.schema.json",
                Path::new("/w/raw.schema.json"),
                "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"type\":\"object\"}",
            ),
        ] {
            assert!(
                is_inert(state.for_document(
                    &uri(uri_text),
                    text,
                    path,
                    &DmlsConfig::default(),
                    &roots,
                    &crate::context::test_support::resolution_for(path),
                )),
                "path-only activation is forbidden for {path:?}"
            );
        }
    }

    /// Escape-bearing scalars once let the lexical claim over-reach on
    /// well-formed ordinary YAML, and the resulting disagreement with the
    /// authoritative parser reached an `expect_err` on a successful parse.
    /// Such a disagreement must deactivate, never crash.
    #[test]
    fn escaped_quotes_stay_inert_without_panicking() {
        let state = OverlayState::default();
        let roots = [PathBuf::from("/w")];
        for (uri_text, path, text) in [
            (
                "file:///w/raw.schema.json",
                Path::new("/w/raw.schema.json"),
                r#"{"$schema":"https://example.com/quo\"ted","type":"object"}"#,
            ),
            (
                "file:///w/quoted.yaml",
                Path::new("/w/quoted.yaml"),
                "description: \"some text\nkind: schema\n\"\n",
            ),
            (
                "file:///w/single.yaml",
                Path::new("/w/single.yaml"),
                "description: 'multi\nkind: schema\n'\n",
            ),
        ] {
            assert!(
                is_inert(state.for_document(
                    &uri(uri_text),
                    text,
                    path,
                    &DmlsConfig::default(),
                    &roots,
                    &crate::context::test_support::resolution_for(path),
                )),
                "escape-bearing ordinary YAML must stay inert: {path:?}"
            );
        }
    }

    /// Whether `overlay` activates nothing: no overlay at all (a non-YAML
    /// buffer), or a YAML document that is no schema envelope and selects no
    /// schema.
    fn is_inert(overlay: Option<DocumentOverlay>) -> bool {
        overlay.is_none_or(|overlay| {
            !overlay.is_standalone_schema()
                && overlay.yaml_document.as_ref().is_some_and(|yaml| {
                    matches!(yaml.outcome, YamlDocumentOutcome::NoSchema | YamlDocumentOutcome::Unvalidated)
                })
        })
    }

    #[test]
    fn combined_schema_retains_its_local_types_through_malformed_edits() {
        for (good, malformed) in [
            (
                "kind: schema\n$schema:\n  title: label\ntypes:\n  label: string(required)\n",
                "kind: schema\n$schema:\n  title: label\ntypes:\n  label: [\n",
            ),
            (
                "{kind: schema, $schema: {title: label}, types: {label: string}}",
                "{kind: schema, $schema: {title: label}, types: {label: [}}",
            ),
        ] {
            let state = OverlayState::default();
            let doc = uri("file:///w/schema.yaml");
            let path = Path::new("/w/schema.yaml");
            let roots = [PathBuf::from("/w")];
            let resolution = crate::context::test_support::resolution_for(path);
            let first = state.for_document(&doc, good, path, &DmlsConfig::default(), &roots, &resolution).unwrap();
            let SchemaAuthoringState::Standalone { model: Some(first_model), .. } = &first.schema_authoring else {
                panic!("valid combined document is standalone");
            };
            assert!(first_model.local_types.is_some());
            let current = state.for_document(&doc, malformed, path, &DmlsConfig::default(), &roots, &resolution)
                .expect("malformed combined schema stays active");
            let SchemaAuthoringState::Standalone { model: Some(retained), stale: true, error: Some(_), .. } = &current.schema_authoring else {
                panic!("last-good model and current failure must be retained");
            };
            assert!(Arc::ptr_eq(first_model, retained));
            let repaired = state.for_document(&doc, good, path, &DmlsConfig::default(), &roots, &resolution).unwrap();
            assert!(matches!(repaired.schema_authoring, SchemaAuthoringState::Standalone { stale: false, error: None, .. }));
        }
    }

    #[test]
    fn standalone_last_good_survives_malformed_yaml_and_shape_edits() {
        let state = OverlayState::default();
        let doc = uri("file:///w/schema.yaml");
        let path = Path::new("/w/schema.yaml");
        let roots = [PathBuf::from("/w")];
        let good = "kind: schema\n$schema:\n  title: string(required)\n";
        let first = state
            .for_document(&doc, good, path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(path))
            .expect("valid schema overlay");
        let SchemaAuthoringState::Standalone { model: Some(first_model), .. } =
            &first.schema_authoring
        else {
            panic!("valid standalone model");
        };

        for malformed in ["kind: schema\n$schema:\n\tbad: string\n", "kind: schema\n$schema: 42\n"] {
            let current = state
                .for_document(&doc, malformed, path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(path))
                .expect("lexical claim remains active");
            let SchemaAuthoringState::Standalone { model, stale, error, .. } =
                &current.schema_authoring
            else {
                panic!("malformed claimed document stays standalone");
            };
            let retained = model.as_ref().expect("last-good model retained");
            assert!(Arc::ptr_eq(first_model, retained));
            assert!(*stale);
            assert!(error.is_some(), "current text owns a parser error");
            assert!(matches!(
                current.suggestions,
                SuggestionState::Standalone { error: Some(_), .. }
            ));
        }

        let fresh = OverlayState::default();
        let malformed = fresh
            .for_document(
                &uri("file:///w/fresh.yaml"),
                "kind: schema\n$schema:\n\tbad: string\n",
                Path::new("/w/fresh.yaml"),
                &DmlsConfig::default(),
                &roots,
                &crate::context::test_support::resolution_for(Path::new("/w/fresh.yaml")),
            )
            .expect("lexical claim activates diagnostics");
        let SchemaAuthoringState::Standalone { model, stale, error, .. } =
            malformed.schema_authoring
        else {
            panic!("fresh malformed claim is standalone");
        };
        assert!(model.is_none(), "no semantic model may be invented");
        assert!(!stale);
        assert!(error.is_some());
    }

    #[test]
    fn forget_clears_standalone_last_good_state() {
        let state = OverlayState::default();
        let doc = uri("file:///w/schema.yaml");
        let path = Path::new("/w/schema.yaml");
        let roots = [PathBuf::from("/w")];
        state
            .for_document(
                &doc,
                "kind: schema\n$schema:\n  title: string\n",
                path,
                &DmlsConfig::default(),
                &roots,
                &crate::context::test_support::resolution_for(path),
            )
            .expect("seed standalone model");
        state.forget(&doc);
        let overlay = state
            .for_document(
                &doc,
                "kind: schema\n$schema: 42\n",
                path,
                &DmlsConfig::default(),
                &roots,
                &crate::context::test_support::resolution_for(path),
            )
            .expect("claimed malformed overlay");
        let SchemaAuthoringState::Standalone { model, stale, error, .. } =
            overlay.schema_authoring
        else {
            panic!("standalone state");
        };
        assert!(model.is_none());
        assert!(!stale);
        assert!(error.is_some());
    }

    #[test]
    fn shipped_schema_corpus_uses_content_classification() {
        let root = biscuit_test_harness::manifest_dir!().join("../docs/schemas");
        let expected = std::collections::BTreeMap::from([
            ("env.yaml".to_string(), "ready"),
            ("err.yaml".to_string(), "ready"),
        ]);
        let state = OverlayState::default();
        let roots = [root.clone()];
        let mut observed = std::collections::BTreeMap::new();
        for entry in std::fs::read_dir(&root).expect("schema corpus") {
            let entry = entry.expect("schema artifact");
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("yaml") {
                continue;
            }
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            let text = std::fs::read_to_string(&path).expect("read artifact");
            let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
            let classification = match state.for_document(
                &doc,
                &text,
                &path,
                &DmlsConfig::default(),
                &roots,
                &crate::context::test_support::resolution_for(&path),
            ) {
                Some(DocumentOverlay {
                    schema_authoring:
                        SchemaAuthoringState::Standalone { model: Some(_), error: None, .. },
                    ..
                }) => "ready",
                Some(DocumentOverlay {
                    schema_authoring:
                        SchemaAuthoringState::Standalone { error: Some(_), .. },
                    ..
                }) => "error",
                None => "inactive",
                Some(overlay) if !overlay.is_standalone_schema() => "inactive",
                Some(_) => "other",
            };
            observed.insert(name, classification);
        }
        assert_eq!(observed, expected);
    }

    fn write_trigger_fixture(root: &Path) {
        std::fs::create_dir_all(root.join("schemas")).unwrap();
        std::fs::write(
            root.join("schemas/prompt.yaml"),
            "$schema:\n  model: string(required)\n",
        )
        .unwrap();
        std::fs::write(
            root.join("schemas/prompt.trigger.yaml"),
            "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: prompt.yaml\n",
        )
        .unwrap();
    }

    fn copy_dialect_fixture(root: &Path) {
        let source = biscuit_test_harness::manifest_dir!()
            .join("../tests/fixtures/schema-triggers");
        for directory in ["schemas", "docs"] {
            std::fs::create_dir_all(root.join(directory)).unwrap();
            for entry in std::fs::read_dir(source.join(directory)).unwrap() {
                let entry = entry.unwrap();
                std::fs::copy(entry.path(), root.join(directory).join(entry.file_name())).unwrap();
            }
        }
    }

    #[test]
    fn trigger_activation_uses_workspace_boundary() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write_trigger_fixture(root);
        let path = root.join("doc.md");
        let text = "---\nprompt: hello\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();

        let overlay = state
            .for_document(&doc, text, &path, &DmlsConfig::default(), &[root.to_path_buf()], &crate::context::test_support::resolution_for(&path))
            .unwrap();
        let bundle = ready_bundle(&overlay);
        let report = bundle.effective.validate(&bundle.frontmatter_json);
        assert!(
            report.problems.iter().any(|problem| problem.message.contains("model")),
            "matching trigger must contribute its required property: {:?}",
            report.problems
        );

        let outside = root.parent().unwrap().join("outside.md");
        let outside_uri: Uri =
            url::Url::from_file_path(&outside).unwrap().as_str().parse().unwrap();
        let overlay = state
            .for_document(
                &outside_uri,
                text,
                &outside,
                &DmlsConfig::default(),
                &[root.to_path_buf()],
                &crate::context::test_support::resolution_for(&outside),
            )
            .unwrap();
        let report = ready_bundle(&overlay).effective.validate(
            &ready_bundle(&overlay).frontmatter_json,
        );
        assert!(report.valid, "outside-workspace documents must not discover triggers");
    }

    #[test]
    fn trigger_activation_has_yaml_hysteresis_and_transactional_registry() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write_trigger_fixture(root);
        let path = root.join("doc.md");
        let good = "---\nprompt: hello\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let roots = [root.to_path_buf()];

        let first = state
            .for_document(&doc, good, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&path))
            .unwrap();
        assert!(!ready_bundle(&first).effective.validate(&ready_bundle(&first).frontmatter_json).valid);

        let broken = "---\nprompt:\n\tbad: yaml\n---\n";
        let stale = state
            .for_document(&doc, broken, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&path))
            .unwrap();
        assert!(stale.stale);
        assert!(
            !ready_bundle(&stale).effective.validate(&ready_bundle(&stale).frontmatter_json).valid,
            "a malformed edit must retain the prior activation"
        );

        std::fs::write(
            root.join("schemas/prompt.trigger.yaml"),
            "kind: schema-trigger\nmatch: {}\n",
        )
        .unwrap();
        state.invalidate_trigger_inputs(&[root.join("schemas/prompt.trigger.yaml")]);
        let skipped = state
            .for_document(&doc, good, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&path))
            .unwrap();
        assert!(
            ready_bundle(&skipped)
                .effective
                .validate(&ready_bundle(&skipped).frontmatter_json)
                .valid,
            "a saved malformed envelope is skipped: its trigger no longer applies"
        );
    }

    #[test]
    fn repeated_overlay_builds_skip_the_registry_but_keep_schema_freshness() {
        use crate::work_counters::work_counts;

        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        write_trigger_fixture(&root);
        let local = root.join("local.yaml");
        std::fs::write(&local, "$schema:\n  owner: string(required)\n").unwrap();
        let path = root.join("doc.md");
        let text = "---\nprompt: hello\n$schema: ./local.yaml\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let roots = [root.clone()];
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let missing = |overlay: &DocumentOverlay| -> Vec<String> {
            let bundle = ready_bundle(overlay);
            bundle
                .effective
                .validate(&bundle.frontmatter_json)
                .problems
                .into_iter()
                .map(|problem| problem.message)
                .collect()
        };
        let build = || {
            state
                .for_document(&doc, text, &path, &DmlsConfig::default(), &roots, &resolution)
                .unwrap()
        };
        let first = missing(&build());
        assert!(first.iter().any(|message| message.contains("model")), "trigger payload: {first:?}");
        assert!(first.iter().any(|message| message.contains("owner")), "document schema: {first:?}");

        let before = work_counts();
        for _ in 0..3 {
            build();
        }
        let work = work_counts().since(before);
        // Only the document's own `$schema` file is re-hashed per build; the
        // trigger payload and the schema roots are not touched.
        assert_eq!((work.registry_scans, work.enumerations, work.reads), (0, 0, 3), "{work:?}");

        // The document's `$schema` file keeps its read-on-lookup freshness: an
        // edit with no watched event still re-assembles.
        std::fs::write(&local, "$schema:\n  reviewer: string(required)\n").unwrap();
        let edited = missing(&build());
        assert!(edited.iter().any(|message| message.contains("reviewer")), "{edited:?}");
        assert!(edited.iter().any(|message| message.contains("model")), "{edited:?}");
    }

    #[test]
    fn the_server_overlay_build_only_looks_registries_up() {
        use crate::work_counters::work_counts;

        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        write_trigger_fixture(&root);
        let path = root.join("doc.md");
        let text = "---\nprompt: hello\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let roots = [root.clone()];
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let build = || {
            state
                .for_document_timed(&doc, None, text, &path, &DmlsConfig::default(), &roots, &resolution, &RequestTimings::untimed())
                .unwrap()
        };
        let triggered = |overlay: &DocumentOverlay| {
            let bundle = ready_bundle(overlay);
            !bundle.effective.validate(&bundle.frontmatter_json).valid
        };

        let before = work_counts();
        assert!(!triggered(&build()), "no registry is installed yet, and the build prepares none");
        assert_eq!(work_counts().since(before).registry_scans, 0);

        let need = state.registry_demand(text, &path, &roots, &resolution).expect("not prepared");
        assert_eq!(need.path, path);
        assert!(state.prepare_registry(&need.path, &roots, &need.context));
        assert!(state.prepare_hosts(&need.context), "the configuration's registrations load");
        assert!(state.registry_demand(text, &path, &roots, &resolution).is_none(), "fresh");
        assert!(triggered(&build()), "the installed registry's trigger applies");
    }

    #[test]
    fn each_kind_of_install_changes_the_stamp_and_a_lookup_does_not() {
        use darkmatter::markdown::schemas::slots::grants::{Grant, GrantDecision, GrantScope, GrantTarget};

        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        write_trigger_fixture(&root);
        std::fs::write(root.join("contract.yaml"), "$schema:\n  port: number\n").unwrap();
        let state = OverlayState::default();
        let roots = [root.clone()];
        let (doc, data) = (root.join("doc.md"), root.join("data.yaml"));
        let context = |path: &Path| crate::context::test_support::resolution_in_repository(&root, path);
        let look_up = |path: &Path, text: &str| {
            let uri = uri(url::Url::from_file_path(path).unwrap().as_str());
            let untimed = RequestTimings::untimed();
            state.for_document_timed(&uri, None, text, path, &DmlsConfig::default(), &roots, &context(path), &untimed);
            state.registry_demand(text, path, &roots, &context(path));
            state.unframed_host(path, &context(path));
        };
        let resolution = context(&doc);
        let resolved = resolution.context().unwrap();
        let contract = YamlNeed {
            text: Arc::from("$schema: ./contract.yaml\nport: 1\n"),
            generation: context(&data).generation(),
        };

        let mut stamp = state.installed_stamp(&doc);
        let mut step = |name: &str, install: &dyn Fn()| {
            look_up(&doc, "---\nprompt: hello\n---\n\nbody\n");
            look_up(&data, &contract.text);
            assert_eq!(state.installed_stamp(&doc), stamp, "looking up before {name}");
            install();
            let installed = state.installed_stamp(&doc);
            assert_ne!(installed, stamp, "{name}");
            stamp = installed;
        };
        step("a trigger registry", &|| assert!(state.prepare_registry(&doc, &roots, resolved)));
        step("host registrations", &|| assert!(state.prepare_hosts(resolved)));
        step("a YAML contract", &|| {
            let resolution = context(&data);
            assert!(state.prepare_yaml_contract(&data, &contract, &roots, resolution.context().unwrap()));
        });
        std::fs::remove_dir_all(root.join("schemas")).unwrap();
        std::fs::write(root.join("schemas"), "not a folder").unwrap();
        state.invalidate_all_trigger_registries();
        step("a trigger registry that failed", &|| {
            state.prepare_registry(&doc, &roots, resolved);
        });
        step("a slot grant", &|| {
            state.slots().add_once(Grant {
                decision: GrantDecision::Allow,
                target: GrantTarget::File(root.join("contract.yaml")),
                scope: GrantScope::Once,
            });
        });
    }

    #[test]
    fn trigger_payload_edit_skips_the_trigger_without_failing_the_document() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write_trigger_fixture(root);
        let path = root.join("doc.md");
        let good = "---\nprompt: hello\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let roots = [root.to_path_buf()];

        // Seed: the trigger activates and contributes its `model` required
        // property, so the document is invalid (missing `model`).
        let first = state
            .for_document(&doc, good, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&path))
            .unwrap();
        let first_report =
            ready_bundle(&first).effective.validate(&ready_bundle(&first).frontmatter_json);
        assert!(
            first_report.problems.iter().any(|p| p.message.contains("model")),
            "initial activation must contribute the `model` required property: {:?}",
            first_report.problems
        );

        // Edit the PAYLOAD file to an invalid shape (root union). The envelope
        // is untouched; only the payload becomes non-mergeable, so discovery
        // skips the trigger: the document must NOT flap to
        // `SchemaOutcome::Failed`, and the skipped trigger's property is gone.
        std::fs::write(
            root.join("schemas/prompt.yaml"),
            "$schema:\n  - model: string(required)\n  - title: string(required)\n",
        )
        .unwrap();
        state.invalidate_trigger_inputs(&[root.join("schemas/prompt.yaml")]);

        let skipped = state
            .for_document(&doc, good, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&path))
            .unwrap();
        let skipped_report = ready_bundle(&skipped)
            .effective
            .validate(&ready_bundle(&skipped).frontmatter_json);
        assert!(
            !skipped_report.problems.iter().any(|p| p.message.contains("model")),
            "a skipped trigger contributes nothing: {:?}",
            skipped_report.problems
        );
        let transitions = state.take_trigger_diagnostic_transitions();
        assert_eq!(transitions.len(), 1);
        assert!(transitions[0].finding.is_some(), "the skipped trigger's warning is published");
    }

    #[test]
    fn each_skipped_trigger_publishes_and_clears_its_own_warning() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let schemas = root.join("schemas");
        std::fs::create_dir(&schemas).unwrap();
        let a_envelope = schemas.join("a.trigger.yaml");
        let a_payload = schemas.join("a.yaml");
        let b_envelope = schemas.join("b.trigger.yaml");
        let b_payload = schemas.join("b.yaml");
        std::fs::write(
            &a_envelope,
            "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: a.yaml\n",
        )
        .unwrap();
        std::fs::write(&a_payload, "$schema:\n  model: string(required)\n").unwrap();
        std::fs::write(
            &b_envelope,
            "kind: schema-trigger\nmatch:\n  task: string(required)\n$schema: b.yaml\n",
        )
        .unwrap();
        std::fs::write(&b_payload, "$schema:\n  provider: string(required)\n").unwrap();

        let path = root.join("doc.md");
        let text = "---\nprompt: hello\n---\n\nbody\n";
        let state = OverlayState::default();
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let roots = [root.to_path_buf()];

        let initial = state
            .for_document(&doc, text, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&path))
            .unwrap();
        let initial_report =
            ready_bundle(&initial).effective.validate(&ready_bundle(&initial).frontmatter_json);
        assert!(
            initial_report.problems.iter().any(|problem| problem.message.contains("model")),
            "the matching trigger must contribute to the schema: {:?}",
            initial_report.problems
        );

        std::fs::remove_file(&a_payload).unwrap();
        state.invalidate_trigger_inputs(std::slice::from_ref(&a_payload));
        let skipped_a = state
            .for_document(&doc, text, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&path))
            .unwrap();
        let transitions = state.take_trigger_diagnostic_transitions();
        assert_eq!(transitions.len(), 1);
        assert_eq!(transitions[0].path, a_envelope);
        assert!(transitions[0].finding.is_some());

        std::fs::write(&a_payload, "$schema:\n  model: string(required)\n").unwrap();
        std::fs::remove_file(&b_payload).unwrap();
        state.invalidate_trigger_inputs(&[a_payload.clone(), b_payload.clone()]);
        let skipped_b = state
            .for_document(&doc, text, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_for(&path))
            .unwrap();
        let transitions = state.take_trigger_diagnostic_transitions();
        assert_eq!(transitions.len(), 2);
        assert_eq!(transitions[0].path, a_envelope);
        assert!(transitions[0].finding.is_none(), "A's repaired warning must clear");
        assert_eq!(transitions[1].path, b_envelope);
        assert!(transitions[1].finding.is_some(), "B's warning must publish");

        // Each overlay serves the current valid subset: A's `model` only
        // while A loads.
        for (overlay, has_model) in [(&skipped_a, false), (&skipped_b, true)] {
            let bundle = ready_bundle(overlay);
            let report = bundle.effective.validate(&bundle.frontmatter_json);
            assert_eq!(
                report.problems.iter().any(|problem| problem.message.contains("model")),
                has_model,
                "{:?}",
                report.problems
            );
        }
    }

    #[test]
    fn dialect_family_matches_cli_parity_corpus() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        copy_dialect_fixture(root);
        let state = OverlayState::default();
        let roots = [root.to_path_buf()];

        for (document, required) in [
            ("claudine.md", "provider"),
            ("inline-compose.md", "output"),
            ("sequence.md", "sequence_name"),
        ] {
            let path = root.join("docs").join(document);
            let text = std::fs::read_to_string(&path).unwrap();
            let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
            let overlay = state
                .for_document(&doc, &text, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_in_repository(root, &path))
                .unwrap();
            let bundle = ready_bundle(&overlay);
            let report = bundle.effective.validate(&bundle.frontmatter_json);
            assert!(
                report.problems.iter().any(|problem| problem.message.contains(required)),
                "{document} must activate only its `{required}` payload: {:?}",
                report.problems
            );
        }

        let path = root.join("docs/plain.md");
        let text = std::fs::read_to_string(&path).unwrap();
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let overlay = state
            .for_document(&doc, &text, &path, &DmlsConfig::default(), &roots, &crate::context::test_support::resolution_in_repository(root, &path))
            .unwrap();
        let bundle = ready_bundle(&overlay);
        assert!(bundle.effective.validate(&bundle.frontmatter_json).valid);
    }

    #[test]
    fn sibling_only_bare_reference_reaches_dmls_schema_diagnostic_state() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::create_dir_all(root.join("schemas")).unwrap();
        std::fs::write(
            root.join("docs/local.yaml"),
            "$schema:\n  title: string(required)\n",
        )
        .unwrap();
        let path = root.join("docs/doc.md");
        let text = "---\n$schema: local.yaml\ntitle: Test\n---\nBody\n";
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let overlay = OverlayState::default()
            .for_document(
                &doc,
                text,
                &path,
                &DmlsConfig::default(),
                &[root.to_path_buf()],
                &crate::context::test_support::resolution_in_repository(root, &path),
            )
            .unwrap();
        let SchemaOutcome::Failed(error) = overlay.schema else {
            panic!("sibling-only bare reference must fail schema preparation");
        };
        assert!(error.to_string().contains("./local.yaml"));
    }

    #[test]
    fn repairing_a_malformed_imported_schema_reassembles_an_unchanged_buffer() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let shape = root.join("shape.yaml");
        std::fs::write(&shape, "$schema:\n  title: [\n").unwrap();
        let path = root.join("doc.md");
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let text = "---\n$schema: ./shape.yaml\ntitle: one\n---\n\nbody\n";
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let state = OverlayState::default();
        let build = || {
            state
                .for_document_timed(&doc, Some(1), text, &path, &DmlsConfig::default(), std::slice::from_ref(&root), &resolution, &RequestTimings::untimed())
                .expect("frontmatter overlay")
        };
        let failed = build();
        assert!(matches!(&failed.schema, SchemaOutcome::Failed(error) if matches!(**error, SchemaError::SchemaDocument { .. })));
        assert!(matches!(build().schema, SchemaOutcome::Failed(_)), "an unchanged failure stays cached");

        std::fs::write(&shape, "$schema:\n  title: string\n").unwrap();
        let repaired = build();
        assert!(ready_bundle(&repaired).effective.validate(&ready_bundle(&repaired).frontmatter_json).valid);
        assert!(!Arc::ptr_eq(&failed.analysis, &repaired.analysis), "the repair starts a new analysis");
        assert!(repaired.analysis.root().properties.contains_key("title"));
    }

    #[test]
    fn frontmatter_analysis_is_shared_until_an_input_changes() {
        use crate::work_counters::work_counts;
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        std::fs::write(root.join("shape.yaml"), "$schema:\n  title: string\n").unwrap();
        let path = root.join("doc.md");
        let doc: Uri = url::Url::from_file_path(&path).unwrap().as_str().parse().unwrap();
        let text = "---\n$schema: ./shape.yaml\ntitle: one\n---\n\nbody\n";
        let roots = [root.clone()];
        let in_repository = crate::context::test_support::resolution_in_repository(&root, &path);
        let state = OverlayState::default();
        let build = |revision: i32, text: &str, config: &DmlsConfig, resolution: &DocumentResolution| {
            let overlay = state
                .for_document_timed(&doc, Some(revision), text, &path, config, &roots, resolution, &RequestTimings::untimed())
                .expect("frontmatter overlay");
            assert!(
                overlay.ast.as_ref().zip(overlay.analysis.ast()).is_some_and(|(own, shared)| Arc::ptr_eq(own, shared)),
                "the overlay reads the analysis's tree"
            );
            overlay.analysis
        };
        let config = DmlsConfig::default();
        let shared = |left: &Arc<FrontmatterAnalysis>, right: &Arc<FrontmatterAnalysis>| Arc::ptr_eq(left, right);

        let first = build(1, text, &config, &in_repository);
        assert!(first.root().properties.contains_key("title"));
        let before = work_counts();
        assert!(shared(&first, &build(1, text, &config, &in_repository)), "a fresh overlay shares the snapshot");
        assert_eq!(work_counts().since(before).root_assemblies, 0);

        let revised = build(2, text, &config, &in_repository);
        assert!(!shared(&first, &revised), "a new revision with the same text replaces it");
        let edited = build(3, &text.replace("one", "two"), &config, &in_repository);
        assert!(!shared(&revised, &edited), "an edit replaces it");

        std::fs::write(root.join("shape.yaml"), "$schema:\n  title: string\n  added: string\n").unwrap();
        let reimported = build(3, &text.replace("one", "two"), &config, &in_repository);
        assert!(!shared(&edited, &reimported), "an imported-schema change replaces it");
        assert!(reimported.root().properties.contains_key("added"));
        assert!(!edited.root().properties.contains_key("added"), "a retained snapshot keeps its own inputs");

        let mut strict = DmlsConfig::default();
        strict.schema.strict = !config.schema.strict;
        let reconfigured = build(3, &text.replace("one", "two"), &strict, &in_repository);
        assert!(!shared(&reimported, &reconfigured), "a configuration change replaces it");
        let other_context = crate::context::test_support::resolution_in(&root, &path);
        let recontexted = build(3, &text.replace("one", "two"), &strict, &other_context);
        assert!(!shared(&reconfigured, &recontexted), "a context change replaces it");

        let malformed = build(4, "---\n$schema: ./shape.yaml\ntitle: [\n---\n\nbody\n", &strict, &other_context);
        assert!(!shared(&recontexted, &malformed), "a malformed buffer is its own snapshot");
        assert!(
            Arc::ptr_eq(malformed.ast().unwrap(), recontexted.ast().unwrap()),
            "over the last-good tree"
        );
        let repaired = build(5, &text.replace("one", "two"), &strict, &other_context);
        assert!(!shared(&malformed, &repaired), "a repair replaces it");

        state.forget(&doc);
        assert_eq!(Arc::strong_count(&repaired), 1, "closing drops the cache's snapshot");
        assert!(!shared(&repaired, &build(5, &text.replace("one", "two"), &strict, &other_context)));
    }

    /// A repository with a `schemas/` root holding `shape.yaml`, and the
    /// path of a document at its top.
    fn schema_reference_fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("schemas")).unwrap();
        std::fs::write(root.join("schemas/shape.yaml"), "$schema:\n  title: string\n").unwrap();
        let path = root.join("doc.md");
        (dir, root, path)
    }

    fn schema_references_of(
        state: &OverlayState,
        root: &Path,
        path: &Path,
        text: &str,
        resolution: &DocumentResolution,
    ) -> Arc<SchemaReferenceFacts> {
        let overlay = state
            .for_document(&uri("file:///w/doc.md"), text, path, &DmlsConfig::default(), &[root.to_path_buf()], resolution)
            .expect("frontmatter overlay");
        overlay.schema_references
    }

    /// `(pointer, reference, found path or creation path)` of each fact.
    fn fact_rows(facts: &SchemaReferenceFacts) -> Vec<(String, String, Option<PathBuf>)> {
        use simplified_schema::resolve::SelectionOutcome;
        facts
            .entries
            .iter()
            .map(|fact| {
                let target = match &fact.selection.as_ref().expect("roots read").outcome {
                    SelectionOutcome::Found(path) => Some(path.clone()),
                    SelectionOutcome::Missing { creation, .. } => creation.clone(),
                    SelectionOutcome::SiblingOnly { creation, .. } => Some(creation.clone()),
                    SelectionOutcome::Failed(_) => None,
                };
                (fact.pointer.clone(), fact.reference.clone(), target)
            })
            .collect()
    }

    #[test]
    fn schema_reference_facts_cover_the_scalar_and_root_union_string_items() {
        let (_dir, root, path) = schema_reference_fixture();
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let state = OverlayState::default();

        let scalar = schema_references_of(&state, &root, &path, "---\n$schema: shape.yaml\n---\n", &resolution);
        assert_eq!(
            fact_rows(&scalar),
            [("/$schema".to_string(), "shape.yaml".to_string(), Some(root.join("schemas/shape.yaml")))]
        );

        let quoted = schema_references_of(&state, &root, &path, "---\n$schema: \"shape.yaml\"\n---\n", &resolution);
        assert_eq!(fact_rows(&quoted), fact_rows(&scalar), "a quoted string is the same reference");

        let union = "---\n$schema:\n  - shape.yaml\n  - title: string\n  - './local.yaml'\n  - 12\n---\n";
        let union = schema_references_of(&state, &root, &path, union, &resolution);
        assert_eq!(
            fact_rows(&union),
            [
                ("/$schema/0".to_string(), "shape.yaml".to_string(), Some(root.join("schemas/shape.yaml"))),
                ("/$schema/2".to_string(), "./local.yaml".to_string(), Some(root.join("local.yaml"))),
            ],
            "an inline mapping arm and a number are not references"
        );
    }

    #[test]
    fn schema_reference_facts_skip_values_that_are_not_strings() {
        let (_dir, root, path) = schema_reference_fixture();
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let state = OverlayState::default();
        for text in [
            "---\n$schema:\n  title: string\n---\n",
            "---\n$schema: { title: string }\n---\n",
            "---\n$schema: null\n---\n",
            "---\n$schema:\n---\n",
            "---\n$schema: 12\n---\n",
            "---\n$schema: true\n---\n",
            "---\nbase: &s shape.yaml\n$schema: *s\n---\n",
            "---\n$schema: [null, 3]\n---\n",
            "---\ntitle: shape.yaml\n---\n",
        ] {
            let facts = schema_references_of(&state, &root, &path, text, &resolution);
            assert!(facts.entries.is_empty(), "{text:?}: {:?}", fact_rows(&facts));
        }
    }

    #[test]
    fn schema_reference_facts_keep_the_last_good_text_while_mid_edit() {
        let (_dir, root, path) = schema_reference_fixture();
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let state = OverlayState::default();
        let good = schema_references_of(&state, &root, &path, "---\n$schema: shape.yaml\n---\n", &resolution);
        let stale = schema_references_of(
            &state,
            &root,
            &path,
            "---\n$schema: other.yaml\ntitle: [\n---\n",
            &resolution,
        );
        assert_eq!(fact_rows(&stale), fact_rows(&good), "a malformed buffer keeps the last-good facts");
    }

    #[test]
    fn schema_reference_facts_need_a_context() {
        let (_dir, root, path) = schema_reference_fixture();
        let resolution = DocumentResolution::from_failure(crate::context::ContextFailure::NotProvided);
        let state = OverlayState::default();
        let facts = schema_references_of(&state, &root, &path, "---\n$schema: shape.yaml\n---\n", &resolution);
        assert!(facts.entries.is_empty());
    }

    #[test]
    fn unreadable_schema_roots_fail_every_reference_without_guessing_a_root() {
        let (_dir, root, path) = schema_reference_fixture();
        // A root file that is not UTF-8 fails the trigger registry's scan.
        std::fs::write(root.join("schemas/binary.yaml"), [0xff, 0xfe, 0x00]).unwrap();
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let state = OverlayState::default();
        let text = "---\n$schema:\n  - shape.yaml\n  - ./local.yaml\n---\n";
        let facts = schema_references_of(&state, &root, &path, text, &resolution);
        let pointers: Vec<&str> = facts.entries.iter().map(|fact| fact.pointer.as_str()).collect();
        assert_eq!(pointers, ["/$schema/0", "/$schema/1"]);
        for fact in &facts.entries {
            assert!(
                matches!(fact.selection.as_ref().map_err(|error| &**error), Err(SchemaError::Io { path, .. }) if path.ends_with("binary.yaml")),
                "{fact:?}"
            );
        }
    }

    #[test]
    fn a_cached_schema_reselects_when_a_probed_location_changes() {
        let (_dir, root, path) = schema_reference_fixture();
        let resolution = crate::context::test_support::resolution_in_repository(&root, &path);
        let state = OverlayState::default();
        let text = "---\n$schema: ./local.yaml\ntitle: x\n---\n";
        let build = || {
            state
                .for_document(&uri("file:///w/doc.md"), text, &path, &DmlsConfig::default(), std::slice::from_ref(&root), &resolution)
                .unwrap()
        };

        let missing = build();
        assert_eq!(fact_rows(&missing.schema_references)[0].2, Some(root.join("local.yaml")));
        assert!(matches!(missing.schema, SchemaOutcome::Failed(_)));
        assert!(Arc::ptr_eq(&missing.schema_references, &build().schema_references), "an unchanged miss stays cached");

        std::fs::write(root.join("local.yaml"), "$schema:\n  title: string\n").unwrap();
        let created = build();
        assert!(
            matches!(
                created.schema_references.entries[0].selection.as_ref().unwrap().outcome,
                simplified_schema::resolve::SelectionOutcome::Found(ref found) if *found == root.join("local.yaml")
            ),
            "creating the missing file reselects"
        );
        assert!(created.bundle().is_some(), "and the schema reassembles");

        std::fs::write(root.join("local.yaml"), "$schema: [\n").unwrap();
        let broken = build();
        assert!(matches!(broken.schema, SchemaOutcome::Failed(_)), "editing the selected file refreshes it");

        std::fs::remove_file(root.join("local.yaml")).unwrap();
        let deleted = build();
        assert!(matches!(
            deleted.schema_references.entries[0].selection.as_ref().unwrap().outcome,
            simplified_schema::resolve::SelectionOutcome::Missing { .. }
        ));
    }

    fn composition_overlay(state: &OverlayState, root: &Path, text: &str) -> DocumentOverlay {
        let doc_path = root.join("doc.md");
        state
            .for_document(
                &uri("file:///w/doc.md"),
                text,
                &doc_path,
                &DmlsConfig::default(),
                &[root.to_path_buf()],
                &crate::context::test_support::resolution_for(&doc_path),
            )
            .unwrap()
    }

    /// `check` applied to the first composition failure of a failed outcome.
    fn composition_failure<R>(overlay: &DocumentOverlay, check: impl FnOnce(&SchemaError) -> R) -> R {
        fn find(error: &SchemaError) -> Option<&SchemaError> {
            match error {
                SchemaError::Aggregate { errors } => errors.iter().find_map(find),
                SchemaError::ReferencedSchema { source, .. } => find(source),
                SchemaError::CompositionReference { .. } | SchemaError::InvalidCompositionTarget { .. } => Some(error),
                _ => None,
            }
        }
        match &overlay.schema {
            SchemaOutcome::Failed(error) => check(find(error).unwrap_or_else(|| panic!("no composition failure in {error}"))),
            _ => panic!("expected a failed schema"),
        }
    }

    /// A Markdown importer composing a file that does not exist yet reports
    /// the lookup with its typed cause, and creating the file (on disk, or
    /// as an unsaved buffer) reassembles the importer's schema.
    #[test]
    fn a_missing_composition_target_keeps_its_cause_and_its_appearance_refreshes() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let text = "---\n$schema:\n  order: '{ ...base@./types.yaml, price: number }'\n---\n";
        let state = OverlayState::default();

        let missing = composition_overlay(&state, &root, text);
        composition_failure(&missing, |error| {
            let SchemaError::CompositionReference { operand, source, .. } = error else {
                panic!("expected a composition lookup failure: {error:?}");
            };
            assert_eq!(operand, "base@./types.yaml");
            assert!(
                matches!(**source, SchemaError::NoMatch { .. } | SchemaError::Unresolved { .. }),
                "the typed cause is kept: {source:?}"
            );
        });

        // An unsaved buffer at the probed location counts as the file.
        let types = root.join("types.yaml");
        state.set_schema_buffer(&types, Some("$schema:\n  base: '{ id: string }'\n"));
        let buffered = composition_overlay(&state, &root, text);
        assert!(buffered.bundle().is_some(), "an unsaved target resolves");
        assert!(buffered.named_types.get("./types.yaml").is_some(), "and is in the catalog");

        // An unsaved edit to an ineligible definition fails again.
        state.set_schema_buffer(&types, Some("$schema:\n  base: 'string[]'\n"));
        let ineligible = composition_overlay(&state, &root, text);
        composition_failure(&ineligible, |error| {
            assert!(matches!(error, SchemaError::InvalidCompositionTarget { .. }), "{error:?}");
        });

        state.set_schema_buffer(&types, None);
        assert!(matches!(composition_overlay(&state, &root, text).schema, SchemaOutcome::Failed(_)));
        std::fs::write(&types, "$schema:\n  base: '{ id: string }'\n").unwrap();
        assert!(composition_overlay(&state, &root, text).bundle().is_some(), "creating the file on disk refreshes");
    }

    /// An unsaved edit of an imported file that exists on disk is that
    /// file's change for a Markdown importer, and closing the buffer goes
    /// back to the file.
    #[test]
    fn an_unsaved_edit_of_a_composed_file_refreshes_the_importer() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let types = root.join("types.yaml");
        std::fs::write(&types, "$schema:\n  base: '{ id: string }'\n").unwrap();
        let text = "---\n$schema:\n  order:\n    $extends: [base@./types.yaml]\n---\n";
        let state = OverlayState::default();
        let saved = composition_overlay(&state, &root, text);
        assert!(saved.bundle().is_some());
        assert!(Arc::ptr_eq(&ready_bundle(&saved), &ready_bundle(&composition_overlay(&state, &root, text))), "unchanged stays cached");

        state.set_schema_buffer(&types, Some("$schema:\n  base: number\n"));
        composition_failure(&composition_overlay(&state, &root, text), |error| {
            assert!(matches!(error, SchemaError::InvalidCompositionTarget { .. }), "{error:?}");
        });
        state.set_schema_buffer(&types, None);
        assert!(composition_overlay(&state, &root, text).bundle().is_some(), "the file on disk again");
    }

    /// A target that fails inside its file keeps that file's located
    /// failure through the composition error that wraps it.
    #[test]
    fn a_composition_target_file_failure_is_located_in_that_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        std::fs::write(root.join("types.yaml"), "kind: schema\n$schema:\n  base: '{ id: string( }'\n").unwrap();
        let text = "---\n$schema:\n  order:\n    $extends: base@./types.yaml\n    price: number\n---\n";
        let overlay = composition_overlay(&OverlayState::default(), &root, text);
        composition_failure(&overlay, |error| {
            assert!(matches!(error, SchemaError::CompositionReference { .. }), "{error:?}");
        });
        let SchemaOutcome::Failed(error) = &overlay.schema else {
            panic!("expected a failed schema");
        };
        assert!(
            overlay.file_failures.contains_key(&root.join("types.yaml")),
            "the target file's failure is located: {error:?} / {:?}",
            overlay.file_failures.keys().collect::<Vec<_>>()
        );
    }

    const IMPORTER: &str = "---\n$schema:\n  order: '{ ...base@./types.yaml, price: number }'\n---\n";

    /// A state holding the overlay of `doc.md` ([`IMPORTER`]) beside a
    /// `types.yaml` it read, under the returned root.
    fn imported() -> (tempfile::TempDir, PathBuf, OverlayState) {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        std::fs::write(root.join("types.yaml"), "$schema:\n  base: '{ id: string }'\n").unwrap();
        let state = OverlayState::default();
        assert!(composition_overlay(&state, &root, IMPORTER).bundle().is_some());
        (dir, root, state)
    }

    fn importer_owns() -> InputOwners {
        InputOwners { uris: BTreeSet::from(["file:///w/doc.md".to_string()]), ..InputOwners::default() }
    }

    #[test]
    fn a_disk_report_reaches_the_documents_that_read_a_changed_file_and_no_others() {
        let (_dir, root, state) = imported();
        let types = root.join("types.yaml");
        assert_eq!(state.invalidate_trigger_inputs(std::slice::from_ref(&types)), InputOwners::default(), "unchanged bytes");
        assert_eq!(state.invalidate_trigger_inputs(&[root.join("notes.txt")]), InputOwners::default(), "never read");

        std::fs::write(&types, "$schema:\n  base: '{ id: number }'\n").unwrap();
        assert_eq!(state.invalidate_trigger_inputs(std::slice::from_ref(&types)), importer_owns());
        assert_eq!(state.invalidate_trigger_inputs(std::slice::from_ref(&types)), InputOwners::default(), "already dropped");
    }

    /// A closer match created while a schema assembles is recorded as
    /// present though the assembly never saw it, so presence alone would
    /// keep the farther file.
    #[test]
    fn a_disk_report_of_a_searched_location_recorded_as_present_reassembles_the_schema() {
        let (_dir, root, state) = imported();
        let closer = root.join("closer.yaml");
        std::fs::write(&closer, "x: 1\n").unwrap();
        state.inner.lock().unwrap().schema.get_mut("file:///w/doc.md").unwrap().searched.push((closer.clone(), true));
        let before = composition_overlay(&state, &root, IMPORTER);
        assert!(Arc::ptr_eq(&ready_bundle(&before), &ready_bundle(&composition_overlay(&state, &root, IMPORTER))), "cached");

        assert_eq!(state.invalidate_trigger_inputs(std::slice::from_ref(&closer)), importer_owns());
        let after = composition_overlay(&state, &root, IMPORTER);
        assert!(!Arc::ptr_eq(&ready_bundle(&before), &ready_bundle(&after)));
        assert!(!Arc::ptr_eq(&before.analysis, &after.analysis), "what is cached under the schema's key renews too");
    }

    #[test]
    fn a_disk_report_of_a_folder_reaches_what_was_searched_below_it() {
        let (_dir, root, state) = imported();
        state.inner.lock().unwrap().schema.get_mut("file:///w/doc.md").unwrap().searched.push((root.join("later/types.yaml"), false));
        assert_eq!(state.invalidate_trigger_inputs(&[root.join("later")]), importer_owns());
    }

    #[test]
    fn a_buffer_reaches_the_documents_that_read_its_file_once_its_text_differs() {
        let (_dir, root, state) = imported();
        let types = root.join("types.yaml");
        let saved = std::fs::read_to_string(&types).unwrap();
        assert_eq!(state.set_schema_buffer(&types, Some(&saved)), InputOwners::default(), "the file's own text");
        assert_eq!(state.set_schema_buffer(&types, Some("$schema:\n  base: number\n")), importer_owns());
        composition_overlay(&state, &root, IMPORTER);
        assert_eq!(state.set_schema_buffer(&types, None), importer_owns(), "closing it");
        composition_overlay(&state, &root, IMPORTER);
        assert_eq!(state.set_schema_buffer(&root.join("other.yaml"), Some("a: 1\n")), InputOwners::default());
    }

    #[test]
    fn a_location_the_diagnostics_themselves_read_reaches_their_document() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let state = OverlayState::default();
        let doc = uri("file:///w/doc.md");
        let record = || {
            let read = BTreeSet::from([root.join("read.yaml")]);
            state.record_schema_reads(&doc, observed::Observed { read, ..Default::default() });
        };
        record();
        assert_eq!(state.invalidate_trigger_inputs(&[root.join("other.yaml")]), InputOwners::default());
        assert_eq!(state.invalidate_trigger_inputs(&[root.join("read.yaml")]), importer_owns());
        record();
        assert_eq!(state.set_schema_buffer(&root.join("read.yaml"), Some("a: 1\n")), importer_owns());
        record();
        state.forget(&doc);
        assert_eq!(state.invalidate_trigger_inputs(&[root.join("read.yaml")]), InputOwners::default(), "closed");
    }

    #[test]
    fn any_disk_report_reaches_a_yaml_document_whose_contract_failed() {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let state = OverlayState::default();
        let prepare = |name: &str, text: &str| {
            let path = root.join(name);
            let resolution = crate::context::test_support::resolution_in(&root, &path);
            let uri = uri(url::Url::from_file_path(&path).unwrap().as_str());
            state.for_document(&uri, text, &path, &DmlsConfig::default(), std::slice::from_ref(&root), &resolution);
            path
        };
        std::fs::write(root.join("contract.yaml"), "$schema:\n  port: number\n").unwrap();
        prepare("sound.yaml", "$schema: ./contract.yaml\nport: 1\n");
        let failed = prepare("failed.yaml", "$schema: ./missing.yaml\nport: 1\n");

        let owners = state.invalidate_trigger_inputs(&[root.join("notes.txt")]);
        assert_eq!(owners.paths, BTreeSet::from([failed]));
    }
}
