//! Host registration: loading the manifests that `register` entries name
//! into passive host profiles.
//!
//! A `register` entry of `.darkmatter.yaml` names a **host manifest**
//! (`kind: darkmatter-host`, format 3, [`manifest`]), one file a host program
//! publishes that lists every file of its bundle with its BLAKE3 digest:
//! schema triggers, YAML kind definitions, namespace schemas, type
//! libraries, and expression catalogs under `files`, and its lifecycle
//! artifact; each expression catalog's facts companion is derived from the
//! catalog's name and digested too. [`load_registrations`] turns each entry
//! into a [`RegisteredHostProfile`], or into warnings when anything about it
//! is unusable:
//!
//! - [`bundle::load_snapshot`] checks the manifest's format version and
//!   validates it against the shipped closed envelope, then reads every
//!   member once and checks its digest; a manifest of any other format is
//!   refused with an update-and-republish warning;
//! - every member is classified by its own `kind` and prepared from the
//!   verified bytes alone ([`simplified_schema::resolve::bundle`]): an import
//!   outside the listed members, an escape, or a remote reference is refused;
//! - the namespace files form the host's global catalog ([`namespaces`]),
//!   which the lifecycle artifact must be versioned against;
//! - each expression catalog loads with the authored catalog reader and its
//!   verified companion into an analysis-only function set; every function
//!   must be complete, and no canonical name or alias may be claimed by two
//!   of the host's catalogs (a `kind: mutation-schema` file is refused:
//!   hosts define no actions);
//! - a profile is published only when all of it loads: no partial globals,
//!   functions, lifecycle events, trigger payloads, or YAML kinds are ever
//!   exposed.
//!
//! Registration is passive: it writes nothing, fetches nothing, prompts for
//! nothing, installs no function handler, and runs no command. A profile is
//! analysis data, never runtime authority: its function sets are entered
//! only for a document selected for its host, and a call that reaches
//! evaluation fails because only the host process holds the handler.
//!
//! Which host a document belongs to is [`select`]ed over [`RegisteredHosts`]
//! (built on [`agreement`]): a host one of whose triggers matches the
//! document's authored frontmatter and path; the selected host's matched
//! triggers layer into the effective schema through
//! [`DarkmatterSchemas::with_registered_hosts`](crate::markdown::schemas::DarkmatterSchemas::with_registered_hosts).
//!
//! User-facing guide: `darkmatter/docs/topics/host-registration.md`.

// A refusal is a located message plus its related locations, built once
// per refused member and never on a hot path; boxing every `Err` would only
// add noise at each construction site.
#![allow(clippy::result_large_err)]

pub mod bundle;
pub(crate) mod locate;
pub mod manifest;

pub use manifest::{MarkdownSequenceStates, SequenceDetailField, SequenceDetailType};
pub mod merge;
pub mod namespaces;
mod selection;

pub use selection::{AdditiveMember, HostSelection, RegisteredHosts, Selected, registered_prompt_mode, select};

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use biscuit_file::{FileReference, FileReferenceKind, FileResolutionContext, PathIdentity, canonicalize_simplified};
use serde_json::json;
use simplified_schema::SchemaRoot;
use simplified_schema::member_envelope::{AdmittedMember, LIST_RENDERING_KEY, ListRendering, MemberKind, admit_member_text_in};
use simplified_schema::resolve::bundle::{self as resolve_bundle, BundleSources};
use simplified_schema::triggers::assemble::{ResolvedPayload, resolve_registered_trigger_payload};
use simplified_schema::triggers::{
    IdentifyingTrigger, LoadedTrigger, TriggerEnvelope, admit_identifying_trigger, parse_trigger_envelope_from_str,
};
use simplified_schema::yaml_documents::{RegisteredDefinition, RegisteredSource};

use self::bundle::{BundleCompanion, BundleMember, VerifiedSnapshot};
use self::namespaces::{NamespaceMember, PreparedCatalog};
use super::load::{ConfigSnapshot, Registration, SourcePosition, line_column};
use crate::lifecycle::host_profile::{self, HostLifecycleProfile};
use crate::markdown::compose::expression::host::FactsArtifact;
use crate::markdown::compose::expression::catalog::{builtin_name_related, embedded_catalog_source};
use crate::markdown::compose::expression::host::artifact::{FactsNameSite, ReasonSite, analysis_only_sited};
use crate::markdown::compose::expression::{
    Availability, BindingView, HostFunctionCatalog, HostFunctions, HostGlobals, RuntimeBinding, ScopeId, Severity,
    UnavailabilityReason, is_reserved_namespace,
};
use crate::markdown::schemas::catalog::{DARKMATTER_GLOBALS, GlobalCatalog};

/// A `register` entry failed to load (a missing or invalid manifest or
/// member, a refused lifecycle or facts artifact, a host mismatch), or two
/// manifests claim one host with different content. Analysis continues
/// without that host.
pub const HOST_REGISTRATION_CODE: &str = "dm.host.registration";

/// An identifying trigger could match on Darkmatter-owned keys alone.
pub const HOST_IDENTIFY_TOO_BROAD_CODE: &str = simplified_schema::triggers::IDENTIFY_TOO_BROAD_CODE;

/// Two registered hosts identify the same document ([`select`]).
pub const HOST_AMBIGUOUS_CODE: &str = "dm.host.ambiguous";

/// `md compose` composes a document a registered host identifies
/// ([`RegisteredHostProfile::foreign_document_notice`]); a
/// [`Severity::Info`] notice, once per root request.
pub const HOST_FOREIGN_DOCUMENT_CODE: &str = "dm.host.foreign_document";

/// Why a registered host's global has no value when a process other than the
/// host composes a document the host identifies
/// ([`RegisteredHostProfile::analysis_globals`]).
pub const HOST_RUNTIME_ONLY_CODE: &str = "dm.host.runtime_only";

/// One refused registration (or same-host conflict): always a
/// [`Severity::Warning`], located in the file where the problem is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationDiagnostic {
    /// Classified occurrence, retained independently of the compatibility fields.
    pub event: crate::user_events::catalog::EventAttachment,
    /// [`HOST_REGISTRATION_CODE`] or [`HOST_IDENTIFY_TOO_BROAD_CODE`].
    pub code: &'static str,
    #[allow(missing_docs)]
    pub severity: Severity,
    /// What happened, naming the entry and, when one failed, the member.
    pub message: String,
    /// The file the problem is in: the declaring configuration file when
    /// the manifest itself cannot be found, the manifest for its own shape or
    /// a member that cannot be resolved, else the member file.
    pub file: PathBuf,
    /// 1-based line in [`Self::file`], when known.
    pub line: Option<usize>,
    /// 1-based character column, when [`Self::line`] is known.
    pub column: Option<usize>,
    /// The line's text before [`Self::column`], when [`Self::line`] is
    /// known: an editor counts the column in its own position encoding from
    /// it (see [`SourcePosition::line_prefix`]).
    pub line_prefix: Option<String>,
    /// The `register` entry refused.
    pub entry: Registration,
    /// The manifest field of the failing member (`lifecycle`, `files[1]`;
    /// a facts companion's is its catalog's `files` entry); `None` when the
    /// manifest itself failed.
    pub member: Option<String>,
    /// Other locations the problem involves: the earlier declaration a
    /// conflicting name or alias collides with, or the built-in a catalog
    /// name reuses.
    pub related: Vec<RegistrationRelated>,
}

/// A secondary location of a [`RegistrationDiagnostic`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationRelated {
    /// What the location is, as an editor labels it.
    pub message: String,
    #[allow(missing_docs)]
    pub file: PathBuf,
    /// 1-based line in [`Self::file`], when known.
    pub line: Option<usize>,
    /// 1-based character column, when [`Self::line`] is known.
    pub column: Option<usize>,
    /// The line's text before [`Self::column`], when [`Self::line`] is
    /// known.
    pub line_prefix: Option<String>,
}

/// One file a profile read, with the BLAKE3 hash of the bytes read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDependency {
    #[allow(missing_docs)]
    pub path: PathBuf,
    /// [`content_hash`] of the bytes read.
    pub content_hash: String,
}

/// A manifest's identity: two entries naming the same canonical path are
/// one manifest, loaded once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestIdentity {
    /// [`canonicalize_simplified`] of the resolved manifest path.
    pub path: PathBuf,
    /// [`content_hash`] of the manifest bytes.
    pub content_hash: String,
}

/// A registered trigger file: its loaded envelope, resolved payload, and
/// admitted identifying conditions.
///
/// The trigger's payload resolves from its own file inside the bundle, so
/// relative imports (`./action.yaml`) are anchored there. Its `pattern_cwd`
/// is the tree root of the context the registration was loaded in; a caller
/// layering it for a document in another tree sets that document's tree
/// root, as for a user-level schema root.
#[derive(Debug, Clone)]
pub struct RegisteredTrigger {
    /// The loaded trigger, ready for a
    /// [`TriggerRegistry`](simplified_schema::triggers::TriggerRegistry).
    pub trigger: LoadedTrigger,
    /// Its payload, resolved and checked at load; empty for a matcher-only
    /// trigger, which identifies the host and contributes nothing.
    pub payload: ResolvedPayload,
    /// Its bundle-relative path (`schemas/composition.yaml`): its identity
    /// wherever the bundle is installed.
    pub bundle_path: String,
    /// Where its text came from: the installed file, or for an embedded
    /// bundle ([`load_embedded`]) the virtual `<name>/schemas/…` path, which
    /// names no host file. Diagnostics and inspection name it.
    pub location: PathBuf,
    /// Its conditions as admitted against the names `md` owns: every
    /// matching alternative requires a key no `md` document has. `None` for
    /// an additive member (`registration-mode: additive`), which never
    /// identifies its host and so is not held to that rule.
    pub identifying: Option<IdentifyingTrigger>,
}

impl RegisteredTrigger {
    /// Whether the member is additive (`registration-mode: additive`): it
    /// types the keys its payload declares beneath whichever host the
    /// document belongs to, and never selects a host.
    #[must_use]
    pub fn is_additive(&self) -> bool {
        self.trigger.envelope.registration_mode == simplified_schema::triggers::RegistrationMode::Additive
    }

    /// The installed trigger file.
    ///
    /// ## Panics
    ///
    /// For a trigger of an embedded bundle ([`load_embedded`]), whose source
    /// is [`TriggerSource::Embedded`](simplified_schema::triggers::TriggerSource::Embedded)
    /// and names no host file. Code that may meet one reads
    /// [`Self::location`] or the trigger's source instead.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.trigger.source.path().expect("an installed registered trigger is a file")
    }

    /// Whether this trigger came from an embedded bundle.
    #[must_use]
    pub const fn is_embedded(&self) -> bool {
        matches!(self.trigger.source, simplified_schema::triggers::TriggerSource::Embedded { .. })
    }
}

/// One `kind: expression-schema` member: the analysis-only set its catalog
/// and derived facts companion give.
#[derive(Debug, Clone)]
pub struct HostFunctionSet {
    /// The catalog's bundle-relative path (`schemas/project.yaml`).
    pub bundle_path: String,
    /// The function catalog file.
    pub catalog: PathBuf,
    /// The facts companion file.
    pub facts: PathBuf,
    /// Every function complete; no handler is installed.
    pub functions: HostFunctions,
}

/// A registered YAML kind whose documents are lists: a format 4
/// `kind: yaml-schema` member's verified `list-rendering`, and the one kind
/// that member claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredList {
    /// The definition that declares it, as the YAML kind index names it.
    pub source: RegisteredSource,
    /// The one YAML kind the definition claims.
    pub kind: String,
    /// Where the kind keeps its rows and how the host classifies row keys.
    pub rendering: Arc<ListRendering>,
}

/// A registered host: everything its manifest names, loaded together.
/// Immutable once published; share it with `Arc`.
#[derive(Debug)]
pub struct RegisteredHostProfile {
    host: String,
    version: String,
    manifest: ManifestIdentity,
    entries: Vec<Registration>,
    snapshot: Arc<VerifiedSnapshot>,
    triggers: Vec<RegisteredTrigger>,
    /// Set when the profile is built, except by [`load_embedded_deferred`],
    /// which leaves it to the first lookup.
    kinds: OnceLock<DeferredKinds>,
    /// `Some` for a profile of [`load_embedded_deferred`].
    deferred: Option<Deferred>,
    libraries: Vec<String>,
    catalog: PreparedCatalog,
    lifecycle_path: PathBuf,
    lifecycle: Arc<HostLifecycleProfile>,
    functions: Vec<HostFunctionSet>,
    candidates: Vec<PathBuf>,
    /// The checked host layer of each matched set seen so far: the profile
    /// is one revision, so the sorted matched indices are the whole key.
    checked: std::sync::Mutex<Vec<(Vec<usize>, CheckedResult)>>,
}

/// A profile's prepared `kind: yaml-schema` members, in bundle-path order.
#[derive(Debug, Default)]
struct YamlKinds {
    definitions: Vec<RegisteredDefinition>,
    lists: Vec<RegisteredList>,
}

/// The YAML kinds of a profile, with the refusal of each member that did
/// not prepare. A profile prepared eagerly exists only when `refused` is
/// empty.
#[derive(Debug, Default)]
struct DeferredKinds {
    kinds: YamlKinds,
    /// Bundle path of the refused member, and its located refusal.
    refused: Vec<(String, bundle::SnapshotRefusal)>,
}

/// Serves the prepared `$schema` of an embedded `kind: yaml-schema` member,
/// by bundle path, from what the host prepared ahead of time; `None` makes
/// the member prepare from its text ([`load_embedded_deferred`]).
pub type PreparedYamlKinds = fn(&str) -> Option<simplified_schema::resolve::ResolvedSchema>;

/// What [`load_embedded_deferred`] left unprepared.
struct Deferred {
    sources: BundleSources,
    served: PreparedYamlKinds,
    /// The `kind: yaml-schema` members by bundle path, in that order, each
    /// with its admitted `list-rendering`.
    yaml: Vec<(String, Option<ListRendering>)>,
    /// [`RegisteredHostProfile::deferred_refusals`], once asked.
    refusals: OnceLock<Vec<bundle::SnapshotRefusal>>,
}

impl std::fmt::Debug for Deferred {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Deferred").field("yaml", &self.yaml).field("refusals", &self.refusals).finish_non_exhaustive()
    }
}

/// A memoized [`merge::check`] outcome.
type CheckedResult = Result<Arc<merge::CheckedLayer>, merge::TriggerConflict>;

#[allow(missing_docs)]
impl RegisteredHostProfile {
    /// The checked host layer of the triggers at `matched` (indices into
    /// [`Self::triggers`], bundle-path order) that carry a payload, built
    /// once per matched set. Every such payload must be concrete: a caller
    /// with a template payload resolves it and calls [`merge::check`]
    /// itself, uncached, since the result depends on the resolved values.
    ///
    /// ## Errors
    ///
    /// The set's [`merge::TriggerConflict`], memoized like a success.
    pub fn checked_layer(&self, matched: &[usize]) -> CheckedResult {
        let mut key: Vec<usize> = matched.to_vec();
        key.sort_unstable();
        key.dedup();
        if let Some((_, result)) = self.checked.lock().expect("checked layers poisoned").iter().find(|(seen, _)| *seen == key) {
            return result.clone();
        }
        let payloads: Vec<merge::MatchedPayload<'_>> = key
            .iter()
            .filter_map(|&index| Some((index, self.triggers.get(index)?)))
            .filter(|(_, trigger)| trigger.trigger.envelope.payload.is_some())
            .map(|(index, trigger)| merge::MatchedPayload { trigger: index, file: &trigger.location, payload: &trigger.payload })
            .collect();
        let result = merge::check(&payloads).map(Arc::new);
        self.checked.lock().expect("checked layers poisoned").push((key, result.clone()));
        result
    }

    /// The manifest's `host`, which the lifecycle artifact records too.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The manifest's `version`: the host release, not the format.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    #[must_use]
    pub const fn manifest(&self) -> &ManifestIdentity {
        &self.manifest
    }

    /// Every `register` entry naming this manifest, in entry order.
    #[must_use]
    pub fn entries(&self) -> &[Registration] {
        &self.entries
    }

    /// The verified snapshot the profile was prepared from.
    #[must_use]
    pub const fn snapshot(&self) -> &Arc<VerifiedSnapshot> {
        &self.snapshot
    }

    /// The `files` that are schema triggers, in bundle-path order (the
    /// order of `files` has no effect).
    #[must_use]
    pub fn triggers(&self) -> &[RegisteredTrigger] {
        &self.triggers
    }

    /// The `files` that are `kind: yaml-schema` definitions, prepared, in
    /// bundle-path order.
    ///
    /// ## Panics
    ///
    /// For a profile of [`load_embedded_deferred`], when a definition does
    /// not prepare: the host vouched for a bundle the eager loader refuses.
    #[must_use]
    pub fn yaml_kinds(&self) -> &[RegisteredDefinition] {
        &self.prepared_kinds().definitions
    }

    /// The [`Self::yaml_kinds`] whose member declares `list-rendering`
    /// (format 4), in bundle-path order.
    ///
    /// ## Panics
    ///
    /// As [`Self::yaml_kinds`].
    #[must_use]
    pub fn list_kinds(&self) -> &[RegisteredList] {
        &self.prepared_kinds().lists
    }

    fn deferred_kinds(&self) -> &DeferredKinds {
        self.kinds.get_or_init(|| match &self.deferred {
            Some(deferred) => prepare_deferred_kinds(&self.snapshot, deferred, deferred.served),
            None => unreachable!("a profile that defers nothing has its YAML kinds"),
        })
    }

    fn prepared_kinds(&self) -> &YamlKinds {
        let prepared = self.deferred_kinds();
        assert!(
            prepared.refused.is_empty(),
            "host `{}` loaded its embedded registration with `load_embedded_deferred`, but a YAML kind does not prepare: {:#?}",
            self.host,
            prepared.refused,
        );
        &prepared.kinds
    }

    /// Every refusal of the preparation [`load_embedded_deferred`] put off,
    /// run now and once: each `kind: yaml-schema` member that does not
    /// prepare from its text (one the host serves prepared included), and
    /// each member's declared type that does not resolve. Empty
    /// for a profile that defers nothing, and for a deferred one exactly
    /// when [`load_embedded`] loads the same snapshot.
    ///
    /// A caller that publishes, lists, or reports on the bundle as a whole
    /// asks this before trusting the profile.
    #[must_use]
    pub fn deferred_refusals(&self) -> &[bundle::SnapshotRefusal] {
        let Some(deferred) = &self.deferred else { return &[] };
        deferred.refusals.get_or_init(|| deferred_refusals(&self.snapshot, deferred, &prepare_deferred_kinds(&self.snapshot, deferred, |_| None)))
    }

    /// The bundle-relative paths of the `files` that are types-only
    /// libraries, sorted.
    #[must_use]
    pub fn libraries(&self) -> &[String] {
        &self.libraries
    }

    /// The host's global catalog: one global per namespace file.
    #[must_use]
    pub const fn globals(&self) -> &Arc<GlobalCatalog> {
        &self.catalog.catalog
    }

    /// The namespace files the catalog was prepared from, in bundle-path
    /// order: where each global is declared.
    #[must_use]
    pub fn namespaces(&self) -> &[NamespaceMember] {
        &self.catalog.namespaces
    }

    /// The namespace file that declares global `name`.
    #[must_use]
    pub fn namespace(&self, name: &str) -> Option<&NamespaceMember> {
        self.catalog.namespaces.iter().find(|member| member.namespace == name)
    }

    /// The `catalog_hash` the lifecycle artifact was checked against
    /// ([`namespaces::namespace_catalog_hash`]).
    #[must_use]
    pub fn catalog_hash(&self) -> &str {
        &self.catalog.hash
    }

    #[must_use]
    pub fn lifecycle_path(&self) -> &Path {
        &self.lifecycle_path
    }

    #[must_use]
    pub const fn lifecycle(&self) -> &Arc<HostLifecycleProfile> {
        &self.lifecycle
    }

    /// The expression catalogs' analysis-only sets, in bundle-path order.
    /// No two share a canonical name or alias (case-insensitively).
    #[must_use]
    pub fn functions(&self) -> &[HostFunctionSet] {
        &self.functions
    }

    /// Every file the load read (the manifest and each member), once each,
    /// in read order, with the hash of the bytes read.
    #[must_use]
    pub fn dependencies(&self) -> &[HostDependency] {
        self.snapshot.dependencies()
    }

    /// Every location the load looked at, present or not: the manifest, each
    /// member, and each unlisted path a member's reference resolved to. What
    /// a watcher observes so a republish is noticed.
    #[must_use]
    pub fn candidates(&self) -> &[PathBuf] {
        &self.candidates
    }

    /// The host's verified Markdown sequence state contract.
    pub fn markdown_sequence_states(&self) -> Option<&MarkdownSequenceStates> {
        self.snapshot.markdown_sequence_states()
    }

    /// The content revision ([`VerifiedSnapshot::revision`]): the same for
    /// two installs of one release wherever they are, and independent of the
    /// order of `files`; any member byte changes it.
    #[must_use]
    pub fn revision(&self) -> &str {
        self.snapshot.revision()
    }

    /// The globals a process other than this host declares while composing a
    /// document the host identifies: every root of the host's global catalog
    /// and lifecycle registry, each [`Availability::Unavailable`] with
    /// [`HOST_RUNTIME_ONLY_CODE`]. Analysis therefore knows the roots (a read
    /// of `seq` is no undeclared document property), and a runtime read fails
    /// as any unavailable global does; no value is ever manufactured.
    ///
    /// A root `md` owns (a baseline property, a Darkmatter global, a reserved
    /// namespace) or that an `md` event declares itself (`err`, `timing`) is
    /// left out, so registration never changes what such a name means.
    /// `None` when no root remains.
    #[must_use]
    pub fn analysis_globals(&self) -> Option<HostGlobals> {
        let md = crate::lifecycle::md_host::registry();
        let event_roots: BTreeSet<String> = crate::lifecycle::registry::CoreEvent::ALL
            .into_iter()
            .filter_map(|event| md.id(event.darkmatter_name()))
            .flat_map(|id| md.globals(id).globals().map(|global| global.root().to_string()).collect::<Vec<_>>())
            .collect();
        let mut roots: Vec<(String, String)> = Vec::new();
        let declared = self
            .globals()
            .globals()
            .map(|global| (global.name().to_string(), global.description().unwrap_or_default().to_string()))
            .chain(self.lifecycle.registry().host_globals().iter().map(|root| (root.to_string(), String::new())));
        for (root, description) in declared {
            let owned = is_reserved_namespace(&root) || md_owned_names().contains(&root) || event_roots.contains(&root);
            if !owned && !roots.iter().any(|(seen, _)| *seen == root) {
                roots.push((root, description));
            }
        }
        if roots.is_empty() {
            return None;
        }
        let reason = UnavailabilityReason::new(HOST_RUNTIME_ONLY_CODE).with_parameter("host", json!(self.host));
        let mut view = BindingView::builder(ScopeId::new(format!("{}.analysis", self.host)));
        for (root, description) in &roots {
            view = view.declare(root.clone(), description.clone(), Availability::Unavailable(reason.clone()));
        }
        let view = Arc::new(view.build().ok()?);
        let runtime = roots.into_iter().map(|(root, _)| (root, RuntimeBinding::unavailable(reason.clone())));
        HostGlobals::associate(view, runtime).ok()
    }

    /// The [`HOST_FOREIGN_DOCUMENT_CODE`] notice for `document`, which this
    /// host identifies and `md compose` composes: it names the host, the
    /// events `md` runs (`shared_events`), and the host's own command.
    #[must_use]
    pub fn foreign_document_notice(&self, document: &Path, shared_events: &[&str]) -> RegistrationDiagnostic {
        let host = &self.host;
        let events: Vec<String> = shared_events.iter().map(|event| format!("`{event}`")).collect();
        let events = match events.as_slice() {
            [] => String::from("none of its lifecycle events"),
            [only] => format!("only its {only} event"),
            [rest @ .., last] => format!("only its {} and {last} events", rest.join(", ")),
        };
        RegistrationDiagnostic {
            event: Default::default(),
            code: HOST_FOREIGN_DOCUMENT_CODE,
            severity: Severity::Info,
            message: format!(
                "this is a `{host}` document: `md compose` checks it against `{host}`'s schemas, composes its body, \
                 and runs {events}; run `{host} compose` to run it as `{host}` does"
            ),
            file: document.to_path_buf(),
            line: None,
            column: None,
            line_prefix: None,
            entry: self.entries.first().cloned().unwrap_or_else(|| Registration {
                reference: self.manifest.path.display().to_string(),
                index: 0,
                declared_in: self.manifest.path.clone(),
                revision: super::load::ConfigRevision::User,
                at: None,
            }),
            member: None,
            related: Vec::new(),
        }
    }
}

/// What [`load_registrations`] loaded.
#[derive(Debug, Default)]
pub struct LoadedRegistrations {
    /// One profile per distinct manifest that loaded, in entry order.
    pub profiles: Vec<Arc<RegisteredHostProfile>>,
    /// One or more warnings per refused entry, in entry order.
    pub diagnostics: Vec<RegistrationDiagnostic>,
    /// Every location a refused entry's load read or looked at, present or
    /// not (its manifest, every member of every attempt, and each unlisted
    /// path a member's reference resolved to): what a watcher observes so
    /// the creation or repair of any of them loads the host.
    pub watches: Vec<PathBuf>,
}

impl LoadedRegistrations {
    /// These registrations prepared again from the verified snapshots their
    /// profiles hold, reading no manifest and no member: a second view of
    /// one load (an editor's compatibility projection, prepared inside
    /// [`with_legacy_sharing`](simplified_schema::resolve::presentation::with_legacy_sharing))
    /// describes the same release, with the same dependencies and
    /// candidates, whatever was published since the load. Refused entries
    /// keep their findings and watches. A profile whose snapshot no longer
    /// prepares in the current mode keeps its first preparation.
    ///
    /// `context` and `owned` are the ones the load was given.
    #[must_use]
    pub fn reprepared(&self, context: &FileResolutionContext, owned: &BTreeSet<String>) -> Self {
        let profiles = self
            .profiles
            .iter()
            .map(|profile| {
                let snapshot = VerifiedSnapshot::clone(&profile.snapshot);
                let again = match snapshot.embedded_bundle() {
                    Some(_) => {
                        let context = embedded_context(&snapshot);
                        profile_of(snapshot, &context, owned)
                    }
                    None => profile_of(snapshot, context, owned),
                };
                match again {
                    Ok(mut again) => {
                        again.entries.clone_from(&profile.entries);
                        Arc::new(again)
                    }
                    Err(_) => Arc::clone(profile),
                }
            })
            .collect();
        Self { profiles, diagnostics: self.diagnostics.clone(), watches: self.watches.clone() }
    }
}

/// Loads every valid `register` entry of `snapshot` (user entries first,
/// then the repository's). An invalid entry is already a finding of the
/// snapshot and is not reported again.
///
/// `context` is the request's captured context; each entry resolves in a
/// context derived from it and anchored at the file that declares it.
/// `owned` holds the top-level names Darkmatter owns, which no registered
/// trigger may rely on alone ([`md_owned_names`]).
#[must_use]
pub fn load_registrations(
    snapshot: &ConfigSnapshot,
    context: &FileResolutionContext,
    owned: &BTreeSet<String>,
) -> LoadedRegistrations {
    load_entries(&snapshot.registrations().entries, context, owned)
}

/// [`load_registrations`] over `entries`. Entries resolving to one canonical
/// manifest load it once; a refused manifest is reported once, for the first
/// entry naming it.
#[must_use]
pub fn load_entries(
    entries: &[Registration],
    context: &FileResolutionContext,
    owned: &BTreeSet<String>,
) -> LoadedRegistrations {
    let mut manifests: Vec<(PathIdentity, Option<RegisteredHostProfile>)> = Vec::new();
    let mut loaded = LoadedRegistrations::default();
    for entry in entries {
        let path = match locate_manifest(entry, context) {
            Ok(path) => path,
            Err(refusal) => {
                loaded.diagnostics.push(refusal.into_diagnostic(entry));
                continue;
            }
        };
        let identity = PathIdentity::new(&path);
        if let Some((_, profile)) = manifests.iter_mut().find(|(seen, _)| *seen == identity) {
            if let Some(profile) = profile {
                profile.entries.push(entry.clone());
            }
            continue;
        }
        match load_manifest(&path, context, owned) {
            Ok(mut profile) => {
                profile.entries.push(entry.clone());
                manifests.push((identity, Some(profile)));
            }
            Err(refused) => {
                loaded.diagnostics.extend(refused.refusals.into_iter().map(|refusal| refusal.into_diagnostic(entry)));
                for watch in refused.watches {
                    if !loaded.watches.contains(&watch) {
                        loaded.watches.push(watch);
                    }
                }
                manifests.push((identity, None));
            }
        }
    }
    loaded.profiles = manifests.into_iter().filter_map(|(_, profile)| profile.map(Arc::new)).collect();
    loaded
}

/// The top-level names the `md` host owns: the resolved baseline's
/// properties, `md`'s lifecycle event keys (Darkmatter's own spellings,
/// `composed` and `failed` included), and Darkmatter's globals. Computed
/// once from those sources.
#[must_use]
pub fn md_owned_names() -> &'static BTreeSet<String> {
    static NAMES: OnceLock<BTreeSet<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names = BTreeSet::new();
        match GlobalCatalog::darkmatter().baseline() {
            Some((SchemaRoot::Single(shape), _)) => names.extend(shape.properties.keys().cloned()),
            Some((SchemaRoot::Union(arms), _)) => {
                for arm in arms {
                    if let simplified_schema::SchemaArm::Inline(shape) = arm {
                        names.extend(shape.properties.keys().cloned());
                    }
                }
            }
            None => {}
        }
        names.extend(crate::lifecycle::md_host::registry().authored_event_keys().into_iter().map(str::to_string));
        names.extend(crate::lifecycle::registry::CoreEvent::ALL.into_iter().map(|event| event.darkmatter_name().to_string()));
        names.extend(DARKMATTER_GLOBALS.iter().map(|global| global.name.to_string()));
        names
    })
}

// ── same-host agreement ─────────────────────────────────────────────────────

/// How the loaded profiles claiming one `host` agree.
#[derive(Debug, Clone)]
pub enum HostClaim {
    /// Every claim has the same [`RegisteredHostProfile::revision`]: the
    /// first stands for all.
    Agreed {
        /// The first claim, in entry order.
        profile: Arc<RegisteredHostProfile>,
        /// The later claims it collapsed.
        collapsed: Vec<Arc<RegisteredHostProfile>>,
    },
    /// Two or more revisions claim the host: none may win selection.
    Conflict {
        #[allow(missing_docs)]
        host: String,
        /// Every claim, in entry order.
        claims: Vec<Arc<RegisteredHostProfile>>,
    },
}

impl HostClaim {
    /// The claimed host.
    #[must_use]
    pub fn host(&self) -> &str {
        match self {
            Self::Agreed { profile, .. } => profile.host(),
            Self::Conflict { host, .. } => host,
        }
    }

    /// One [`HOST_REGISTRATION_CODE`] warning per conflicting claim, at its
    /// manifest's `host`, naming the others; none for an agreed claim. The
    /// text scopes the conflict as selection does: no claim's triggers
    /// apply to Markdown, while [`RegisteredHosts`] still indexes every
    /// claim's YAML kinds.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<RegistrationDiagnostic> {
        let Self::Conflict { host, claims } = self else {
            return Vec::new();
        };
        claims
            .iter()
            // A published profile always has the entry that loaded it.
            .filter_map(|claim| {
                let entry = claim.entries.first()?;
                let others: Vec<String> = claims
                    .iter()
                    .filter(|other| !Arc::ptr_eq(other, claim))
                    .map(|other| format!("`{}`", other.manifest.path.display()))
                    .collect();
                let manifests = claims
                    .iter()
                    .filter(|other| !Arc::ptr_eq(other, claim))
                    .map(|other| biscuit_file::to_forward_slash_string(&other.manifest.path))
                    .collect();
                let refusal = Refusal {
                    event: Default::default(),
                    code: HOST_REGISTRATION_CODE,
                    file: claim.manifest.path.clone(),
                    at: claim.snapshot.host_position().cloned(),
                    member: None,
                    related: Vec::new(),
                    reason: RegistrationReason::HostConflict { host: host.clone(), manifests },
                    message: format!(
                        "claims host `{host}`, which {} also claims with different content; neither's triggers apply to Markdown documents, while each one's YAML kinds stay available and a kind both define differently cannot be selected",
                        others.join(", ")
                    ),
                };
                Some(refusal.classified("integration/conflict").into_diagnostic(entry))
            })
            .collect()
    }
}

/// Groups `profiles` by host, in first-claim order: equal revisions
/// collapse into one [`HostClaim::Agreed`], different ones are a
/// [`HostClaim::Conflict`].
#[must_use]
pub fn agreement(profiles: &[Arc<RegisteredHostProfile>]) -> Vec<HostClaim> {
    let mut groups: Vec<Vec<Arc<RegisteredHostProfile>>> = Vec::new();
    for profile in profiles {
        match groups.iter_mut().find(|group| group[0].host == profile.host) {
            Some(group) => group.push(Arc::clone(profile)),
            None => groups.push(vec![Arc::clone(profile)]),
        }
    }
    groups
        .into_iter()
        .map(|mut group| {
            if group.iter().all(|claim| claim.revision() == group[0].revision()) {
                let profile = group.remove(0);
                HostClaim::Agreed { profile, collapsed: group }
            } else {
                HostClaim::Conflict { host: group[0].host.clone(), claims: group }
            }
        })
        .collect()
}

// ── loading ─────────────────────────────────────────────────────────────────

/// Why one entry was refused, before it is attached to the entry.
struct Refusal {
    event: crate::user_events::catalog::EventAttachment,
    code: &'static str,
    file: PathBuf,
    at: Option<SourcePosition>,
    member: Option<String>,
    /// The native wording, kept on [`RegistrationDiagnostic::message`].
    message: String,
    /// The typed facts a classified event carries instead of `message`.
    reason: RegistrationReason,
    related: Vec<RegistrationRelated>,
}

/// Which registration check refused a host, with the facts that identify
/// what it refused. A classified `integration/*` event sends
/// [`Self::token`] as `detail.reason` and [`Self::facts`] beside it; its
/// template writes the explanation, so no native sentence reaches the event.
/// One function a catalog declares but its facts artifact does not complete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncompleteFunction {
    #[allow(missing_docs)]
    pub name: String,
    /// The class of repair, as a snake_case token: the artifact as a whole
    /// (`artifact_absent`, `artifact_unreadable`, `artifact_malformed`,
    /// `unknown_format_version`, `stale_catalog`), this function's entry
    /// (`missing_entry`, `invalid_entry`), or `name_conflict`.
    pub cause: &'static str,
    /// The JSON pointer of the refused value in the artifact, when the
    /// reader judged one.
    pub pointer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum RegistrationReason {
    /// The `register` entry is not a file reference.
    NotAFileReference,
    /// The `register` entry names a URL; registration fetches nothing.
    RemoteReference,
    /// The `register` entry cannot be resolved.
    UnresolvableReference,
    /// The manifest the entry names does not exist.
    ManifestMissing,
    /// The manifest cannot be read; the operating system's message is quoted.
    ManifestUnreadable { os_error: String },
    /// An embedded bundle's name is not one plain path segment.
    InvalidBundleName { bundle: String },
    /// The manifest is not UTF-8 text.
    ManifestNotUtf8,
    /// The YAML parser refused the manifest; its own message is quoted.
    ManifestYamlSyntax { parser_message: Option<String> },
    /// The manifest is empty.
    ManifestEmpty,
    /// The manifest is not a mapping.
    ManifestNotAMapping,
    /// The manifest writes a field its format does not declare.
    UnknownManifestField { field: String },
    /// The manifest lacks a required field.
    MissingManifestField { field: String },
    /// The manifest schema refused a value; `refusal` is what the validator
    /// said about it.
    ManifestContract { refusal: crate::user_events::document_schema::ValidatorRefusal },
    /// The manifest schema could not judge the manifest.
    ManifestUnjudged,
    /// A member uses a name the bundle reserves for its manifest.
    ReservedMemberName { value: String },
    /// The manifest declares a format this reader does not load.
    UnsupportedFormat { version: i128 },
    /// The manifest does not read as a host manifest; the deserializer's
    /// message is quoted.
    NotAHostManifest { parser_message: String },
    /// `markdown-sequence-states` needs format 4.
    SequenceStatesNeedFormat4,
    /// A format 2 manifest is malformed.
    MalformedPreviousFormat,
    /// A member has no `digests` entry.
    MissingDigest { value: String },
    /// The manifest has no `lifecycle`.
    MissingLifecycle,
    /// An expression catalog's file name does not end in `.yaml` or `.yml`.
    CatalogExtension { value: String },
    /// `digests` lacks a catalog's facts companion.
    MissingCompanionDigest { value: String, companion: String },
    /// Another entry already names a catalog's facts companion.
    CompanionAlreadyNamed { value: String, companion: String, other: String },
    /// A `digests` key names no member.
    StrayDigest { value: String },
    /// Two entries name one bundle file.
    DuplicateMember { value: String, other: String },
    /// Two member paths differ only in letter case.
    CaseCollision { value: String, other: String },
    /// A member path is not a portable relative path inside the bundle.
    InvalidMemberPath { value: String },
    /// A member is missing from the bundle.
    MemberMissing { value: String },
    /// A member's bytes do not match its digest.
    DigestMismatch { value: String, expected_digest: String, actual_digest: String },
    /// A member is reached through a symbolic link or junction.
    LinkedMember { value: String, link: String },
    /// A member cannot be inspected or read; the operating system's message
    /// is quoted.
    MemberUnreadable { value: String, os_error: String },
    /// The bundle's verified bytes cannot serve its members.
    BundleUnavailable,
    /// The snapshot was handed to the loader for the other kind of bundle.
    WrongLoader,
    /// A member is not UTF-8 text.
    MemberNotUtf8,
    /// The YAML parser refused a member; its own message is quoted.
    MemberYamlSyntax { parser_message: Option<String> },
    /// A member's envelope (`kind`, `name`, `format`) is refused at `field`
    /// (`.`-joined below a top-level key; `None` for the whole document),
    /// which `absent` says is missing rather than written wrong.
    MemberEnvelope { field: Option<String>, absent: bool },
    /// A YAML kind definition does not load.
    YamlKindInvalid,
    /// A `list-rendering` definition claims other than one kind.
    ListRenderingKinds { kinds: Vec<String> },
    /// `rows-property` names a property the definition does not declare.
    RowsPropertyUndeclared { rows_property: String },
    /// `rows-property` names a property that is not a list.
    RowsPropertyNotList { rows_property: String },
    /// A types-only library is invalid.
    /// As [`Self::CatalogInvalid`], for a types-only library.
    LibraryInvalid { cause: String, parser_message: Option<String>, grammar: Option<Box<simplified_schema::GrammarFault>> },
    /// A types-only library is not a schema document.
    NotASchemaDocument,
    /// A types-only library declares `$schema`.
    LibraryDeclaresSchema,
    /// A types-only library has no `types`.
    LibraryWithoutTypes,
    /// A namespace file is not a bundle member.
    NotABundleMember { value: String },
    /// A namespace file is not a namespace schema.
    NotANamespaceSchema,
    /// A namespace schema is invalid.
    /// `failure` says which part of the namespace schema is refused
    /// (`envelope`, `unresolved_schema`, `not_one_object`); `cause` and
    /// `parser_message`, and `grammar` are as [`Self::CatalogInvalid`], when
    /// a schema refusal is behind it. `category` is the typed namespace
    /// category failure behind an `envelope` refusal, with every site it
    /// involves; its `schema/*` event replaces this reason's.
    NamespaceInvalid {
        failure: &'static str,
        cause: Option<String>,
        parser_message: Option<String>,
        grammar: Option<Box<simplified_schema::GrammarFault>>,
        category: Option<Box<simplified_schema::NamespaceCategoryError>>,
    },
    /// A namespace name is not a valid root.
    NamespaceNameInvalid { namespace: String },
    /// A namespace name is reserved (`null`, a Darkmatter global).
    NamespaceReserved { namespace: String },
    /// Two files declare one namespace.
    NamespaceDuplicate { namespace: String },
    /// `extend: true` is written on a namespace other than `current`.
    ExtendNotCurrent { namespace: String },
    /// `current` is extended by more than one file.
    CurrentExtendedTwice,
    /// Two extensions of `current` declare one member.
    CurrentMemberRepeated { member_name: String },
    /// An extension of `current` spreads or extends instead of naming members.
    ExtensionNotByName,
    /// An extension of `current` declares a pattern key.
    ExtensionPatternKey { member_name: String },
    /// An extension of `current` redeclares a built-in member.
    BuiltinMemberRedeclared { member_name: String },
    /// An expression catalog has no verified facts companion.
    NoVerifiedCompanion { value: String },
    /// A declared type does not resolve inside the bundle.
    DeclaredTypeUnresolved,
    /// A member is not a schema trigger.
    NotASchemaTrigger,
    /// A trigger's envelope is invalid.
    TriggerInvalid,
    /// A trigger's payload does not load.
    TriggerPayloadInvalid,
    /// An identifying trigger could match a document `md` owns.
    IdentifyTooBroad,
    /// An additive trigger's payload declares a key `md` owns.
    AdditiveOwnedKey { key: String },
    /// The lifecycle artifact does not load.
    LifecycleArtifactInvalid,
    /// The lifecycle artifact binds a root nothing declares.
    LifecycleRootUndeclared { root: String },
    /// The lifecycle artifact records another host.
    LifecycleHostMismatch { host: String, recorded: String },
    /// An expression catalog does not load. `cause` is the reason token of
    /// the schema refusal behind it; `parser_message` quotes the YAML
    /// parser when that is what refused the text, and `grammar` is the type
    /// grammar's verdict when a type string is what failed.
    CatalogInvalid {
        cause: String,
        parser_message: Option<String>,
        grammar: Option<Box<simplified_schema::GrammarFault>>,
        /// The callable rule the catalog broke, when that is what refused it.
        catalog: Option<Box<simplified_schema::CatalogFault>>,
    },
    /// An expression catalog's facts companion does not load.
    FactsInvalid,
    /// Functions of a catalog are incomplete.
    FunctionsIncomplete { functions: Vec<IncompleteFunction> },
    /// Two catalogs claim one function name.
    FunctionNameConflict { function: String },
    /// Two files declare one `name`.
    DuplicateName { declared_name: String },
    /// Two manifests claim one host with different content.
    HostConflict { host: String, manifests: Vec<String> },
    /// Several hosts identify one document.
    AmbiguousHosts { hosts: Vec<String> },
    /// The refusal of a file another member imports.
    Imported { importer: String, reason: Box<RegistrationReason> },
}

impl RegistrationReason {
    /// The snake_case token naming the check, sent as `detail.reason`.
    #[must_use]
    pub fn token(&self) -> &'static str {
        match self {
            Self::NotAFileReference => "not_a_file_reference",
            Self::RemoteReference => "remote_reference",
            Self::UnresolvableReference => "unresolvable_reference",
            Self::ManifestMissing => "manifest_missing",
            Self::ManifestUnreadable { .. } => "manifest_unreadable",
            Self::InvalidBundleName { .. } => "invalid_bundle_name",
            Self::ManifestNotUtf8 => "manifest_not_utf8",
            Self::ManifestYamlSyntax { .. } => "manifest_yaml_syntax",
            Self::ManifestEmpty => "manifest_empty",
            Self::ManifestNotAMapping => "manifest_not_a_mapping",
            Self::UnknownManifestField { .. } => "unknown_manifest_field",
            Self::MissingManifestField { .. } => "missing_manifest_field",
            Self::ManifestContract { .. } => "manifest_contract",
            Self::ManifestUnjudged => "manifest_unjudged",
            Self::ReservedMemberName { .. } => "reserved_member_name",
            Self::UnsupportedFormat { .. } => "unsupported_format",
            Self::NotAHostManifest { .. } => "not_a_host_manifest",
            Self::SequenceStatesNeedFormat4 => "sequence_states_need_format_4",
            Self::MalformedPreviousFormat => "malformed_previous_format",
            Self::MissingDigest { .. } => "missing_digest",
            Self::MissingLifecycle => "missing_lifecycle",
            Self::CatalogExtension { .. } => "catalog_extension",
            Self::MissingCompanionDigest { .. } => "missing_companion_digest",
            Self::CompanionAlreadyNamed { .. } => "companion_already_named",
            Self::StrayDigest { .. } => "stray_digest",
            Self::DuplicateMember { .. } => "duplicate_member",
            Self::CaseCollision { .. } => "case_collision",
            Self::InvalidMemberPath { .. } => "invalid_member_path",
            Self::MemberMissing { .. } => "member_missing",
            Self::DigestMismatch { .. } => "digest_mismatch",
            Self::LinkedMember { .. } => "linked_member",
            Self::MemberUnreadable { .. } => "member_unreadable",
            Self::BundleUnavailable => "bundle_unavailable",
            Self::WrongLoader => "wrong_loader",
            Self::MemberNotUtf8 => "member_not_utf8",
            Self::MemberYamlSyntax { .. } => "member_yaml_syntax",
            Self::MemberEnvelope { .. } => "member_envelope",
            Self::YamlKindInvalid => "yaml_kind_invalid",
            Self::ListRenderingKinds { .. } => "list_rendering_kinds",
            Self::RowsPropertyUndeclared { .. } => "rows_property_undeclared",
            Self::RowsPropertyNotList { .. } => "rows_property_not_list",
            Self::LibraryInvalid { .. } => "library_invalid",
            Self::NotASchemaDocument => "not_a_schema_document",
            Self::LibraryDeclaresSchema => "library_declares_schema",
            Self::LibraryWithoutTypes => "library_without_types",
            Self::NotABundleMember { .. } => "not_a_bundle_member",
            Self::NotANamespaceSchema => "not_a_namespace_schema",
            Self::NamespaceInvalid { .. } => "namespace_invalid",
            Self::NamespaceNameInvalid { .. } => "namespace_name_invalid",
            Self::NamespaceReserved { .. } => "namespace_reserved",
            Self::NamespaceDuplicate { .. } => "namespace_duplicate",
            Self::ExtendNotCurrent { .. } => "extend_not_current",
            Self::CurrentExtendedTwice => "current_extended_twice",
            Self::CurrentMemberRepeated { .. } => "current_member_repeated",
            Self::ExtensionNotByName => "extension_not_by_name",
            Self::ExtensionPatternKey { .. } => "extension_pattern_key",
            Self::BuiltinMemberRedeclared { .. } => "builtin_member_redeclared",
            Self::NoVerifiedCompanion { .. } => "no_verified_companion",
            Self::DeclaredTypeUnresolved => "declared_type_unresolved",
            Self::NotASchemaTrigger => "not_a_schema_trigger",
            Self::TriggerInvalid => "trigger_invalid",
            Self::TriggerPayloadInvalid => "trigger_payload_invalid",
            Self::IdentifyTooBroad => "identify_too_broad",
            Self::AdditiveOwnedKey { .. } => "additive_owned_key",
            Self::LifecycleArtifactInvalid => "lifecycle_artifact_invalid",
            Self::LifecycleRootUndeclared { .. } => "lifecycle_root_undeclared",
            Self::LifecycleHostMismatch { .. } => "lifecycle_host_mismatch",
            Self::CatalogInvalid { .. } => "catalog_invalid",
            Self::FactsInvalid => "facts_invalid",
            Self::FunctionsIncomplete { .. } => "functions_incomplete",
            Self::FunctionNameConflict { .. } => "function_name_conflict",
            Self::DuplicateName { .. } => "duplicate_name",
            Self::HostConflict { .. } => "host_conflict",
            Self::AmbiguousHosts { .. } => "ambiguous_hosts",
            Self::Imported { reason, .. } => reason.token(),
        }
    }

    /// The typed operands beside the token, by detail field name.
    #[must_use]
    pub fn facts(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut facts = serde_json::Map::new();
        let mut put = |name: &str, value: serde_json::Value| { facts.insert(name.to_string(), value); };
        match self {
            Self::ManifestUnreadable { os_error } => put("os_error", json!(os_error)),
            Self::InvalidBundleName { bundle } => put("bundle", json!(bundle)),
            Self::NotAHostManifest { parser_message } => put("parser_message", json!(parser_message)),
            Self::ManifestYamlSyntax { parser_message } | Self::MemberYamlSyntax { parser_message } => {
                if let Some(message) = parser_message { put("parser_message", json!(message)); }
            }
            Self::UnknownManifestField { field } | Self::MissingManifestField { field } => put("field", json!(field)),
            Self::ManifestContract { refusal } => {
                let (field, value) = refusal.fact();
                put(field, value);
            }
            Self::UnsupportedFormat { version } => put("version", json!(version)),
            Self::MissingDigest { value }
            | Self::CatalogExtension { value }
            | Self::StrayDigest { value }
            | Self::InvalidMemberPath { value }
            | Self::MemberMissing { value }
            | Self::NotABundleMember { value }
            | Self::ReservedMemberName { value }
            | Self::NoVerifiedCompanion { value } => put("value", json!(value)),
            Self::MissingCompanionDigest { value, companion } => {
                put("value", json!(value));
                put("companion", json!(companion));
            }
            Self::CompanionAlreadyNamed { value, companion, other } => {
                put("value", json!(value));
                put("companion", json!(companion));
                put("other", json!(other));
            }
            Self::DuplicateMember { value, other } | Self::CaseCollision { value, other } => {
                put("value", json!(value));
                put("other", json!(other));
            }
            Self::DigestMismatch { value, expected_digest, actual_digest } => {
                put("value", json!(value));
                put("expected_digest", json!(expected_digest));
                put("actual_digest", json!(actual_digest));
            }
            Self::LinkedMember { value, link } => {
                put("value", json!(value));
                put("link", json!(link));
            }
            Self::MemberUnreadable { value, os_error } => {
                put("value", json!(value));
                put("os_error", json!(os_error));
            }
            Self::ListRenderingKinds { kinds } => put("kinds", json!(kinds)),
            Self::RowsPropertyUndeclared { rows_property } | Self::RowsPropertyNotList { rows_property } => {
                put("rows_property", json!(rows_property));
            }
            Self::NamespaceNameInvalid { namespace }
            | Self::NamespaceReserved { namespace }
            | Self::NamespaceDuplicate { namespace }
            | Self::ExtendNotCurrent { namespace } => put("namespace", json!(namespace)),
            Self::CurrentMemberRepeated { member_name }
            | Self::ExtensionPatternKey { member_name }
            | Self::BuiltinMemberRedeclared { member_name } => put("member_name", json!(member_name)),
            Self::LifecycleRootUndeclared { root } => put("root", json!(root)),
            Self::AdditiveOwnedKey { key } => put("owned_key", json!(key)),
            Self::LifecycleHostMismatch { host, recorded } => {
                put("host", json!(host));
                put("recorded", json!(recorded));
            }
            Self::MemberEnvelope { field, absent } => {
                if let Some(field) = field { put("field", json!(field)); }
                put("absent", json!(absent));
            }
            Self::CatalogInvalid { cause, parser_message, grammar, catalog } => {
                put("cause", json!(cause));
                if let Some(message) = parser_message { put("parser_message", json!(message)); }
                for (name, value) in grammar.iter().flat_map(|fault| member_grammar_facts(fault)) { put(name, value); }
                if let Some(catalog) = catalog {
                    put("catalog", json!(catalog.rule.token()));
                    if let Some(name) = &catalog.name { put("callable", json!(name)); }
                    if let Some(other) = &catalog.other { put("callable_other", json!(other)); }
                }
            }
            Self::LibraryInvalid { cause, parser_message, grammar } => {
                put("cause", json!(cause));
                if let Some(message) = parser_message { put("parser_message", json!(message)); }
                for (name, value) in grammar.iter().flat_map(|fault| member_grammar_facts(fault)) { put(name, value); }
            }
            Self::NamespaceInvalid { failure, cause, parser_message, grammar, .. } => {
                put("failure", json!(failure));
                if let Some(cause) = cause { put("cause", json!(cause)); }
                if let Some(message) = parser_message { put("parser_message", json!(message)); }
                for (name, value) in grammar.iter().flat_map(|fault| member_grammar_facts(fault)) { put(name, value); }
            }
            Self::FunctionsIncomplete { functions } => put(
                "functions",
                functions
                    .iter()
                    .map(|function| {
                        let mut entry = json!({"name": function.name, "cause": function.cause});
                        if let Some(pointer) = &function.pointer { entry["pointer"] = json!(pointer); }
                        entry
                    })
                    .collect(),
            ),
            Self::FunctionNameConflict { function } => put("function", json!(function)),
            Self::DuplicateName { declared_name } => put("declared_name", json!(declared_name)),
            Self::HostConflict { host, manifests } => {
                put("host", json!(host));
                put("manifests", json!(manifests));
            }
            Self::AmbiguousHosts { hosts } => put("hosts", json!(hosts)),
            Self::Imported { importer, reason } => {
                let mut inner = reason.facts();
                inner.insert("importer".into(), json!(importer));
                return inner;
            }
            _ => {}
        }
        facts
    }
}

impl Refusal {
    fn classified(mut self, code: &str) -> Self {
        let mut record = crate::findings::Diagnostic::projected(self.code, Severity::Warning, self.message.clone(), None);
        record.source = Some(crate::findings::DiagnosticSource {
            file: Some(self.file.clone()), line: self.at.as_ref().map(|at| at.line),
            column: self.at.as_ref().map(|at| at.column), section: None, inserted: false,
        });
        // A `schema/*` template still reads the native wording; the
        // `integration/*` and `system/*` templates own their explanation.
        let mut detail = if code.starts_with("integration/") || code.starts_with("system/") {
            let mut detail = serde_json::Value::Object(self.reason.facts());
            detail["reason"] = self.reason.token().into();
            detail
        } else {
            json!({"reason": self.message})
        };
        if let Some(member) = &self.member { detail["property"] = member.clone().into(); }
        crate::user_events::document::attach(&mut record, code, detail, true);
        self.event = record.event;
        self
    }

    fn with_error(mut self, error: &(dyn std::error::Error + 'static)) -> Self {
        let mut records = crate::markdown::compose::report_diagnostics::error_diagnostics(error);
        if let Some(record) = records.iter_mut().find(|record| record.event.occurrence().is_some()) {
            record.source = Some(crate::findings::DiagnosticSource {
                file: Some(self.file.clone()), line: self.at.as_ref().map(|at| at.line),
                column: self.at.as_ref().map(|at| at.column), section: None, inserted: false,
            });
            record.severity = Severity::Warning;
            record.related = self.related.iter().map(|related| crate::findings::DiagnosticRelated {
                message: related.message.clone(),
                source: crate::findings::DiagnosticSource {
                    file: Some(related.file.clone()), line: related.line, column: related.column, section: None, inserted: false,
                },
            }).collect();
            crate::user_events::document::refresh(record);
            self.event = record.event.occurrence().expect("a classified schema refusal")
                .with_severity(crate::user_events::EventSeverity::Warn).into();
        }
        self
    }

    fn into_diagnostic(self, entry: &Registration) -> RegistrationDiagnostic {
        Labeled { refusal: self, label: None }.into_diagnostic(entry)
    }
}

/// A refusal and the display label of the member it is reported under
/// ([`member_label`]), once [`related`] attributed it.
struct Labeled {
    refusal: Refusal,
    label: Option<String>,
}

impl Labeled {
    fn into_diagnostic(self, entry: &Registration) -> RegistrationDiagnostic {
        let Self { mut refusal, label } = self;
        if refusal.event.occurrence().is_none() {
            let code = if refusal.code == HOST_IDENTIFY_TOO_BROAD_CODE { "integration/always-true" } else { "integration/malformed" };
            refusal = refusal.classified(code);
        }
        let member = match (&refusal.member, &label) {
            (Some(member), Some(label)) => format!(" at `{member}` (`{label}`)"),
            (Some(member), None) => format!(" at `{member}`"),
            (None, _) => String::new(),
        };
        let message = format!(
            "host registration `{}` (entry {} of `register` in `{}`) is not loaded{member}: {}",
            entry.reference, entry.index + 1, entry.declared_in.display(), refusal.message,
        );
        // The entry's identity joins the facts the refusal captured; the
        // composed `message` stays on the compatibility field, and a field
        // the selected template does not declare is never sent.
        if let Some(occurrence) = refusal.event.occurrence() {
            let code = occurrence.facts().classification.as_str();
            // A fact the producer already sent keeps its own meaning (a
            // schema refusal's `reference` names its example file).
            let open = |field: &str| crate::user_events::document::declares_detail(code, field)
                && occurrence.facts().detail().get(field).is_none();
            let mut fields = serde_json::Map::new();
            if open("reference") { fields.insert("reference".into(), entry.reference.clone().into()); }
            if let Some(label) = &label && open("name") { fields.insert("name".into(), label.clone().into()); }
            if let Some(member) = &refusal.member && open("property") { fields.insert("property".into(), member.clone().into()); }
            if let RegistrationReason::Imported { importer, .. } = &refusal.reason && open("importer") {
                fields.insert("importer".into(), importer.clone().into());
            }
            refusal.event = occurrence.with_detail_fields(fields).into();
        }
        RegistrationDiagnostic {
            event: refusal.event,
            code: refusal.code,
            severity: Severity::Warning,
            message,
            file: refusal.file,
            line: refusal.at.as_ref().map(|at| at.line),
            column: refusal.at.as_ref().map(|at| at.column),
            line_prefix: refusal.at.map(|at| at.line_prefix),
            entry: entry.clone(),
            member: refusal.member,
            related: refusal.related,
        }
    }
}

/// A context anchored at `file`, for the references it holds. Registration
/// is passive and grants nothing, so a member may sit outside the tree.
fn anchored_at(context: &FileResolutionContext, file: &Path) -> FileResolutionContext {
    context.for_trusted_external_source(file).allow_external_relative()
}

/// The canonical path of the manifest `entry` names.
fn locate_manifest(entry: &Registration, context: &FileResolutionContext) -> Result<PathBuf, Refusal> {
    let refuse = |reason: RegistrationReason, message: String| Refusal {
        event: Default::default(),
        code: HOST_REGISTRATION_CODE,
        file: entry.declared_in.clone(),
        at: entry.at.clone(),
        member: None,
        message,
        reason,
        related: Vec::new(),
    };
    let path = resolve_local_typed(&entry.reference, &anchored_at(context, &entry.declared_in))
        .map_err(|(reason, message, code)| refuse(reason, message).classified(code))?;
    canonicalize_simplified(&path).map_err(|error| {
        let (code, reason) = if error.kind() == std::io::ErrorKind::NotFound {
            ("integration/missing-file", RegistrationReason::ManifestMissing)
        } else {
            ("system/file/not-readable", RegistrationReason::ManifestUnreadable { os_error: error.to_string() })
        };
        refuse(reason, format!("the manifest `{}` cannot be resolved: {error}", path.display())).classified(code)
    })
}

/// The identity of the existing manifest the `register` entry `reference`
/// names when written in `declared_in`: the canonical file the loader would
/// open for it. Two entries naming one manifest (`~/…` and an absolute path,
/// or entries in the user and repository files) share an identity and load
/// once.
///
/// ## Errors
///
/// Why the entry names no existing local file: a malformed or remote
/// reference, or a missing file.
pub fn manifest_identity(
    reference: &str,
    declared_in: &Path,
    context: &FileResolutionContext,
) -> Result<PathIdentity, String> {
    let path = resolve_local(reference, &anchored_at(context, declared_in))?;
    let canonical = canonicalize_simplified(&path)
        .map_err(|error| format!("the manifest `{}` cannot be resolved: {error}", path.display()))?;
    Ok(PathIdentity::new(&canonical))
}

/// [`manifest_identity`] for an entry whose manifest may be missing: the
/// identity of the file the entry would open, from the first location its
/// resolution probes in the context captured for `declared_in`. `None` for a
/// malformed or remote reference, or one that names no location.
pub(crate) fn manifest_location_identity(
    reference: &str,
    declared_in: &Path,
    context: &FileResolutionContext,
) -> Option<PathIdentity> {
    let parsed = FileReference::new(reference).ok()?;
    if parsed.class().kind == FileReferenceKind::Url {
        return None;
    }
    let detailed = parsed.resolve_detailed(&anchored_at(context, declared_in));
    let location = match detailed.matched_path() {
        Some(path) => path.to_path_buf(),
        None => detailed.probed_paths().next()?,
    };
    Some(location_identity(&location))
}

/// Whether the `register` entry `reference`, written in `declared_in`, names
/// the file at `location`, whether or not either exists: the entry is
/// compared by the location it would open, resolved from `declared_in`'s
/// folder in `context`, so every spelling of the same file matches. This is the rule
/// [`replace_manifest_registration`](super::init::replace_manifest_registration)
/// uses to find the entries of a host's previous manifest, so a host can
/// tell which entries that writer would remove.
#[must_use]
pub fn entry_names_location(reference: &str, declared_in: &Path, context: &FileResolutionContext, location: &Path) -> bool {
    manifest_location_identity(reference, declared_in, context).is_some_and(|identity| identity == location_identity(location))
}

/// The identity of `path` whether or not it exists: its nearest existing
/// ancestor canonicalized, with the missing rest appended, so a missing file
/// under a linked folder compares equal to its other spellings. Equals
/// [`manifest_identity`]'s for an existing file.
pub(crate) fn location_identity(path: &Path) -> PathIdentity {
    let mut missing = Vec::new();
    let mut existing = path;
    loop {
        if let Ok(canonical) = canonicalize_simplified(existing) {
            let full = missing.iter().rev().fold(canonical, |path: PathBuf, name| path.join(name));
            return PathIdentity::new(&full);
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                missing.push(name.to_os_string());
                existing = parent;
            }
            _ => return PathIdentity::new(path),
        }
    }
}

/// The existing local file `reference` names in `context`.
fn resolve_local(reference: &str, context: &FileResolutionContext) -> Result<PathBuf, String> {
    resolve_local_typed(reference, context).map_err(|(_, message, _)| message)
}

/// Why `reference` names no existing local file: the typed reason, its
/// native wording, and the classification it selects.
type ReferenceRefusal = (RegistrationReason, String, &'static str);

fn resolve_local_typed(reference: &str, context: &FileResolutionContext) -> Result<PathBuf, ReferenceRefusal> {
    let parsed = FileReference::new(reference).map_err(|error| {
        (RegistrationReason::NotAFileReference, format!("`{reference}` is not a file reference: {error}"), "integration/malformed")
    })?;
    if parsed.class().kind == FileReferenceKind::Url {
        return Err((
            RegistrationReason::RemoteReference,
            format!("`{reference}` is remote; registration reads only local files and fetches nothing"),
            "integration/malformed",
        ));
    }
    match parsed.resolve_in_context(context) {
        Ok(Some(path)) => Ok(path),
        Ok(None) => Err((RegistrationReason::ManifestMissing, format!("`{reference}` names no existing file"), "integration/missing-file")),
        Err(error) => Err((
            RegistrationReason::UnresolvableReference,
            format!("`{reference}` cannot be resolved: {error}"),
            "integration/malformed",
        )),
    }
}

/// Why a manifest published no profile: every refusal, and what a watcher
/// observes to notice its repair.
struct Refused {
    refusals: Vec<Labeled>,
    watches: Vec<PathBuf>,
}

impl Refused {
    fn one(refusal: Refusal, watches: Vec<PathBuf>) -> Self {
        Self { refusals: vec![Labeled { refusal, label: None }], watches }
    }
}

/// A manifest field written from segments: `files[1]`, `digests.<key>`.
fn field(segments: &[&str]) -> String {
    let mut text = String::new();
    for segment in segments {
        if segment.bytes().all(|byte| byte.is_ascii_digit()) && !segment.is_empty() {
            text.push_str(&format!("[{segment}]"));
        } else {
            if !text.is_empty() {
                text.push('.');
            }
            text.push_str(segment);
        }
    }
    text
}

/// The profile of the manifest at `path`, or every reason it cannot be one.
fn load_manifest(path: &Path, context: &FileResolutionContext, owned: &BTreeSet<String>) -> Result<RegisteredHostProfile, Refused> {
    let snapshot = bundle::load_snapshot(path, context).map_err(|refusal| {
        let mut watches = refusal.candidates.clone();
        watches.extend(refusal.dependencies.iter().map(|dependency| dependency.path.clone()));
        let refusal = Refusal {
            event: refusal.event.clone(),
            code: refusal.code,
            at: refusal.position(),
            file: refusal.file,
            member: refusal.member,
            message: refusal.message,
            reason: refusal.reason,
            related: Vec::new(),
        };
        Refused::one(refusal, dedup(watches))
    })?;
    profile_of(snapshot, context, owned)
}

/// The profile of the installed bundle `snapshot`, prepared in `context`
/// exactly as [`load_registrations`] prepares a `register` entry's verified
/// snapshot: every member classified and prepared, every declared type
/// checked, and the catalog and every artifact (the lifecycle profile, each
/// expression catalog's companion) checked against the members. A diagnostic that has
/// already read the bundle ([`bundle::verify_read`]) learns whether
/// Darkmatter would load it without loading it through a `register` entry.
///
/// `context` is the request's captured context, as for
/// [`load_registrations`]; each member resolves in a context derived from
/// it and anchored at the member.
///
/// ## Errors
///
/// Every refusal, located as for a `register` entry; an embedded snapshot
/// is refused ([`load_embedded`] prepares it).
pub fn load_verified(
    snapshot: VerifiedSnapshot,
    context: &FileResolutionContext,
    owned: &BTreeSet<String>,
) -> Result<RegisteredHostProfile, Vec<bundle::SnapshotRefusal>> {
    let as_refusal = |Labeled { refusal, label }: Labeled| bundle::SnapshotRefusal {
        label,
        ..bundle::SnapshotRefusal::of(refusal, None, Vec::new(), Vec::new())
    };
    if snapshot.embedded_bundle().is_some() {
        let refusal = Refusal {
            event: Default::default(),
            code: HOST_REGISTRATION_CODE,
            file: snapshot.manifest().to_path_buf(),
            at: None,
            member: None,
            message: "the snapshot is embedded; load it with `load_embedded`".to_string(),
            reason: RegistrationReason::WrongLoader,
            related: Vec::new(),
        };
        return Err(vec![as_refusal(Labeled { refusal, label: None })]);
    }
    profile_of(snapshot, context, owned).map_err(|refused| refused.refusals.into_iter().map(as_refusal).collect())
}

/// The profile of the embedded bundle `snapshot`
/// ([`VerifiedSnapshot::from_embedded`]): every member classified and
/// prepared from its verified bytes inside its virtual root, exactly as an
/// installed bundle's members are, with no disk read. Each trigger's source
/// is [`TriggerSource::Embedded`](simplified_schema::triggers::TriggerSource::Embedded)
/// named by its bundle path (`embedded:claudine/schemas/composition.yaml`),
/// so origins and traces never name a host file. A host compiles its own
/// bundle in this way to judge documents in process without an installed
/// registration.
///
/// `prepared` serves payloads the host prepared ahead of time, by trigger
/// bundle path; a trigger it serves is not resolved again. The host
/// vouches that each served payload was prepared from that trigger's
/// verified bytes, with every check registration runs ([`prepare_embedded_payload`]).
///
/// ## Errors
///
/// Every refusal, as for an installed manifest; a snapshot that is not
/// embedded is refused.
pub fn load_embedded(
    snapshot: VerifiedSnapshot,
    owned: &BTreeSet<String>,
    prepared: &dyn Fn(&str) -> Option<ResolvedPayload>,
) -> Result<RegisteredHostProfile, Vec<bundle::SnapshotRefusal>> {
    embedded_profile(snapshot, owned, prepared, None)
}

/// [`load_embedded`] for a bundle the host compiled in and whose eager load
/// its own build or tests prove: the work that only confirms that proof is
/// left out of the load, so a process that never asks for it never pays.
///
/// Two things are put off. Each `kind: yaml-schema` member is prepared at
/// the first lookup of the profile's YAML kinds
/// ([`RegisteredHostProfile::yaml_kinds`], [`RegisteredHostProfile::list_kinds`],
/// and the [`RegisteredHosts`] index over them), all together; one `kinds`
/// serves is taken as served and its text is not resolved, on the same terms
/// as a payload `prepared` serves. The check of
/// every member's declared types, which prepares nothing a document uses,
/// runs only in [`RegisteredHostProfile::deferred_refusals`]. Everything
/// else, triggers, the global catalog, its `catalog_hash`, the lifecycle
/// profile, and the function catalogs, is prepared and refused here exactly
/// as by [`load_embedded`], so host selection and trigger matching do not
/// differ.
///
/// The host must hold [`RegisteredHostProfile::deferred_refusals`] empty for
/// the snapshot (a test of the compiled bundle), and asks it again wherever
/// it reports on the bundle as a whole. An installed bundle has no such
/// proof and is always loaded eagerly.
///
/// ## Errors
///
/// As [`load_embedded`], for everything not put off.
pub fn load_embedded_deferred(
    snapshot: VerifiedSnapshot,
    owned: &BTreeSet<String>,
    prepared: &dyn Fn(&str) -> Option<ResolvedPayload>,
    kinds: PreparedYamlKinds,
) -> Result<RegisteredHostProfile, Vec<bundle::SnapshotRefusal>> {
    embedded_profile(snapshot, owned, prepared, Some(kinds))
}

/// `None` for a load that prepares everything; else what serves the YAML
/// kinds of one that leaves what [`load_embedded_deferred`] names for later.
type Deferral = Option<PreparedYamlKinds>;

fn snapshot_refusal(Labeled { refusal, label }: Labeled) -> bundle::SnapshotRefusal {
    bundle::SnapshotRefusal { label, ..bundle::SnapshotRefusal::of(refusal, None, Vec::new(), Vec::new()) }
}

fn embedded_profile(
    snapshot: VerifiedSnapshot,
    owned: &BTreeSet<String>,
    prepared: &dyn Fn(&str) -> Option<ResolvedPayload>,
    deferral: Deferral,
) -> Result<RegisteredHostProfile, Vec<bundle::SnapshotRefusal>> {
    if snapshot.embedded_bundle().is_none() {
        let refusal = Refusal {
            event: Default::default(),
            code: HOST_REGISTRATION_CODE,
            file: snapshot.manifest().to_path_buf(),
            at: None,
            member: None,
            message: "the snapshot was read from disk; load it through its `register` entry".to_string(),
            reason: RegistrationReason::WrongLoader,
            related: Vec::new(),
        };
        return Err(vec![snapshot_refusal(Labeled { refusal, label: None })]);
    }
    let context = embedded_context(&snapshot);
    profile_with(snapshot, &context, owned, prepared, deferral)
        .map_err(|refused| refused.refusals.into_iter().map(snapshot_refusal).collect())
}

/// The context an embedded bundle prepares in: detached at its virtual
/// root, with no home and no environment, so nothing outside the bundle's
/// verified bytes can be reached through it.
fn embedded_context(snapshot: &VerifiedSnapshot) -> FileResolutionContext {
    FileResolutionContext::from_snapshot(snapshot.bundle_root(), None, std::collections::HashMap::new())
}

/// The embedded trigger at bundle path `path` of `snapshot`
/// ([`VerifiedSnapshot::from_embedded`]), its payload resolved and checked
/// as [`load_embedded`] resolves it: what a host records ahead of time and
/// later serves through `load_embedded`'s `prepared`. `Ok(None)` when the
/// member is not a schema trigger.
///
/// ## Errors
///
/// Why the member does not load as a registered trigger.
pub fn prepare_embedded_payload(
    snapshot: &VerifiedSnapshot,
    path: &str,
    owned: &BTreeSet<String>,
) -> Result<Option<ResolvedPayload>, String> {
    let name = snapshot.embedded_bundle().ok_or_else(|| "the snapshot is not embedded".to_string())?;
    let member = snapshot.files().iter().find(|member| member.path == path).ok_or_else(|| format!("`{path}` is not a member"))?;
    let text = member_text(snapshot, member).ok_or_else(|| format!("`{path}` is not UTF-8 text"))?;
    let admitted = member_kind(text, &member.location, snapshot.format_version()).map_err(|refusal| refusal.message)?;
    if !matches!(admitted.kind, MemberKind::Trigger) {
        return Ok(None);
    }
    let sources = BundleSources::embedded(name, snapshot.bytes().clone()).map_err(|error| error.to_string())?.with_revision(snapshot.revision());
    let context = embedded_context(snapshot);
    let anchor = anchored_at(&context, &member.location);
    let texts = |location: &Path| verified_text(snapshot, location);
    let (loaded, _) = resolve_bundle::with(&sources, || {
        load_trigger(member, &anchor, &context, owned, Some(name), &|_| None, &texts)
    });
    let trigger = loaded.map_err(|refusal| refusal.message)?;
    declared_types(&sources, member, text, &anchor, &texts, &mut Vec::new()).map_err(|refusal| refusal.message)?;
    Ok(Some(trigger.payload))
}

/// The profile of `snapshot`, prepared in `context`.
fn profile_of(snapshot: VerifiedSnapshot, context: &FileResolutionContext, owned: &BTreeSet<String>) -> Result<RegisteredHostProfile, Refused> {
    profile_with(snapshot, context, owned, &|_| None, None)
}

fn profile_with(
    snapshot: VerifiedSnapshot,
    context: &FileResolutionContext,
    owned: &BTreeSet<String>,
    prepared: &dyn Fn(&str) -> Option<ResolvedPayload>,
    deferral: Deferral,
) -> Result<RegisteredHostProfile, Refused> {
    let manifest_hash = snapshot.manifest_hash().to_string();
    let path = snapshot.manifest().to_path_buf();
    let snapshot = Arc::new(snapshot);
    let members = prepare_members(&snapshot, context, owned, prepared, deferral);
    let mut candidates: Vec<PathBuf> = snapshot.candidates().to_vec();
    candidates.extend(members.missing.iter().cloned());
    let candidates = dedup(candidates);
    if !members.refusals.is_empty() {
        let refusals = members.refusals.into_iter().map(|refusal| related(&snapshot, refusal)).collect();
        return Err(Refused { refusals, watches: candidates });
    }
    let Members { triggers, kinds, lists, deferred, libraries, catalog, lifecycle, functions, .. } = members;
    let (Some(catalog), Some((lifecycle_path, lifecycle))) = (catalog, lifecycle) else {
        unreachable!("a preparation without refusals has a catalog and a lifecycle profile");
    };
    let kinds = match &deferred {
        Some(_) => OnceLock::new(),
        None => OnceLock::from(DeferredKinds { kinds: YamlKinds { definitions: kinds, lists }, refused: Vec::new() }),
    };
    Ok(RegisteredHostProfile {
        host: snapshot.host().to_string(),
        version: snapshot.version().to_string(),
        manifest: ManifestIdentity { path, content_hash: manifest_hash },
        entries: Vec::new(),
        triggers,
        kinds,
        deferred,
        libraries,
        catalog,
        lifecycle_path,
        lifecycle: Arc::new(lifecycle),
        functions,
        candidates,
        snapshot,
        checked: std::sync::Mutex::default(),
    })
}

fn dedup(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen: Vec<PathBuf> = Vec::with_capacity(paths.len());
    for path in paths {
        if !seen.contains(&path) {
            seen.push(path);
        }
    }
    seen
}

/// Everything a verified snapshot's members prepare into, with every
/// refusal found.
#[derive(Default)]
struct Members {
    triggers: Vec<RegisteredTrigger>,
    kinds: Vec<RegisteredDefinition>,
    lists: Vec<RegisteredList>,
    /// Under a [`Deferral`], what was left for later.
    deferred: Option<Deferred>,
    libraries: Vec<String>,
    catalog: Option<PreparedCatalog>,
    lifecycle: Option<(PathBuf, HostLifecycleProfile)>,
    functions: Vec<HostFunctionSet>,
    /// Unlisted locations the members' references resolved to.
    missing: Vec<PathBuf>,
    refusals: Vec<Refusal>,
}

/// A `files` member's display `name`, for the registration-wide uniqueness
/// check.
struct Label {
    name: String,
    member: String,
    file: PathBuf,
    at: Option<SourcePosition>,
}

/// Classifies and prepares every member of `snapshot` from its verified
/// bytes alone. Under a [`Deferral`] the `kind: yaml-schema` members
/// are only recorded ([`prepare_deferred_kinds`]) and no declared type is
/// checked ([`deferred_refusals`]).
fn prepare_members(
    snapshot: &VerifiedSnapshot,
    context: &FileResolutionContext,
    owned: &BTreeSet<String>,
    prepared: &dyn Fn(&str) -> Option<ResolvedPayload>,
    deferral: Deferral,
) -> Members {
    let mut members = Members::default();
    let embedded = snapshot.embedded_bundle();
    let sources = match embedded {
        Some(name) => BundleSources::embedded(name, snapshot.bytes().clone()),
        None => BundleSources::on_disk(snapshot.bundle_root(), snapshot.bytes().clone()),
    };
    let sources = match sources {
        Ok(sources) => sources.with_revision(snapshot.revision()),
        Err(error) => {
            members.refusals.push(Refusal {
                event: Default::default(),
                code: HOST_REGISTRATION_CODE,
                file: snapshot.manifest().to_path_buf(),
                at: None,
                member: None,
                message: error.to_string(),
                reason: RegistrationReason::BundleUnavailable,
                related: Vec::new(),
            });
            return members;
        }
    };
    let eager = deferral.is_none();
    let mut deferred_yaml: Vec<(String, Option<ListRendering>)> = Vec::new();
    let mut namespaces: Vec<&str> = Vec::new();
    // Set when a member that is or might be a namespace was refused: the
    // catalog would lack it, so no lifecycle artifact is checked against it.
    let mut catalog_incomplete = false;
    let mut labels: Vec<Label> = Vec::new();
    let mut catalogs: Vec<&BundleMember> = Vec::new();
    let texts = |location: &Path| verified_text(snapshot, location);
    let mut files: Vec<&BundleMember> = snapshot.files().iter().collect();
    files.sort_by(|left, right| left.path.cmp(&right.path));
    for member in files {
        let refuse = |at: Option<SourcePosition>, reason: RegistrationReason, message: String| Refusal {
            event: Default::default(),
            code: HOST_REGISTRATION_CODE,
            file: member.location.clone(),
            at,
            member: Some(member.field.clone()),
            message,
            reason,
            related: Vec::new(),
        };
        let Some(text) = member_text(snapshot, member) else {
            // Reported at its manifest entry ([`related`]). Its kind is
            // unknown, so it might have been a namespace.
            catalog_incomplete = true;
            members.refusals.push(refuse(None, RegistrationReason::MemberNotUtf8, "the file is not UTF-8 text".to_string()));
            continue;
        };
        let anchor = anchored_at(context, &member.location);
        match member_kind(text, &member.location, snapshot.format_version()).map(|admitted| (admitted.kind, admitted.list_rendering)) {
            Ok((MemberKind::Trigger, _)) => {
                let (loaded, reads) = resolve_bundle::with(&sources, || {
                    load_trigger(member, &anchor, context, owned, embedded, prepared, &texts)
                });
                members.missing.extend(reads.missing);
                // A trigger refused for its own problem still declares the
                // `name` its envelope wrote, so it takes part in the label
                // check; only an envelope that does not parse declares none.
                let name = match &loaded {
                    Ok(trigger) => trigger.trigger.envelope.name.clone(),
                    Err(_) => parse_trigger_envelope_from_str(text).ok().flatten().and_then(|envelope| envelope.name),
                };
                if let Some(name) = &name {
                    labels.push(label(name, member, text));
                }
                let loaded = if eager {
                    loaded.and_then(|trigger| declared_types(&sources, member, text, &anchor, &texts, &mut members.missing).map(|()| trigger))
                } else {
                    loaded
                };
                match loaded {
                    Ok(trigger) => members.triggers.push(trigger),
                    Err(refusal) => members.refusals.push(refusal),
                }
            }
            Ok((MemberKind::YamlSchema, rendering)) if !eager => deferred_yaml.push((member.path.clone(), rendering)),
            Ok((MemberKind::YamlSchema, rendering)) => {
                let (kind, missing) = yaml_kind(snapshot, &sources, member, text, rendering, &anchor, |_| None);
                members.missing.extend(missing);
                match kind.and_then(|kind| declared_types(&sources, member, text, &anchor, &texts, &mut members.missing).map(|()| kind)) {
                    Ok((definition, list)) => {
                        members.kinds.push(definition);
                        members.lists.extend(list);
                    }
                    Err(refusal) => members.refusals.push(refusal),
                }
            }
            Ok((MemberKind::Namespace, _)) => namespaces.push(member.path.as_str()),
            Ok((MemberKind::ExpressionSchema, _)) => catalogs.push(member),
            Ok((MemberKind::Library, _)) => match library(text, &member.location) {
                Ok(name) => {
                    if let Some(name) = name {
                        labels.push(label(&name, member, text));
                    }
                    let checked = if eager { declared_types(&sources, member, text, &anchor, &texts, &mut members.missing) } else { Ok(()) };
                    match checked {
                        Ok(()) => members.libraries.push(member.path.clone()),
                        Err(refusal) => members.refusals.push(refusal),
                    }
                }
                Err((at, reason, message)) => members.refusals.push(refuse(at, reason, message)),
            },
            Err(refusal) => {
                // A member refused before its kind was known (not YAML, no
                // or an unknown `kind`) might have been a namespace.
                catalog_incomplete |= refusal.kind.is_none_or(|kind| kind == MemberKind::Namespace);
                members.refusals.push(refuse(refusal.at, refusal.reason, refusal.message));
            }
        }
    }
    members.refusals.extend(duplicate_labels(&labels));

    match namespaces::prepare_catalog(&sources, snapshot.bytes(), &namespaces, context) {
        Ok(_) if catalog_incomplete => {}
        Ok(catalog) => {
            // A namespace's unused declarations are checked once its payload
            // prepared, and before the catalog or the lifecycle artifact
            // checked against it is used.
            let refused = members.refusals.len();
            for member in snapshot.files().iter().filter(|member| eager && namespaces.contains(&member.path.as_str())) {
                let text = member_text(snapshot, member).unwrap_or_default();
                let anchor = anchored_at(context, &member.location);
                if let Err(refusal) = declared_types(&sources, member, text, &anchor, &texts, &mut members.missing) {
                    members.refusals.push(refusal);
                }
            }
            if members.refusals.len() == refused {
                members.catalog = Some(catalog);
            }
        }
        Err(refusals) => members.refusals.extend(refusals.into_iter().map(|refusal| {
            // A namespace category failure keeps its typed `schema/*` event
            // and the sites it involves beside its own.
            let category = match &refusal.reason {
                RegistrationReason::NamespaceInvalid { category: Some(category), .. } => Some(category.clone()),
                _ => None,
            };
            let related = category.iter().flat_map(|category| &category.related).map(|site| {
                let located = locate::category_site(site);
                registration_mark(site.related_note(), located.file, located.at)
            });
            let refusal = Refusal {
                event: Default::default(),
                code: HOST_REGISTRATION_CODE,
                member: snapshot.files().iter().find(|member| member.path == refusal.path).map(|member| member.field.clone()),
                file: refusal.location,
                at: refusal.at,
                message: refusal.message,
                reason: refusal.reason,
                related: related.collect(),
            };
            match category {
                Some(category) => refusal.with_error(&simplified_schema::SchemaError::NamespaceCategory(category)),
                None => refusal,
            }
        })),
    }
    if let Some(catalog) = &members.catalog {
        match load_lifecycle(snapshot, catalog) {
            Ok(lifecycle) => members.lifecycle = Some(lifecycle),
            Err(refusal) => members.refusals.push(refusal),
        }
    }
    let mut sets: Vec<(HostFunctionSet, &BundleCompanion)> = Vec::new();
    for catalog in catalogs {
        let Some(pair) = snapshot.companions().iter().find(|pair| pair.catalog.path == catalog.path) else {
            // The snapshot derives a companion for every catalog it classified.
            members.refusals.push(Refusal {
                event: Default::default(),
                code: HOST_REGISTRATION_CODE,
                file: snapshot.manifest().to_path_buf(),
                at: catalog.at.clone(),
                member: Some(catalog.field.clone()),
                message: format!("`{}` has no verified facts companion", catalog.reference),
                reason: RegistrationReason::NoVerifiedCompanion { value: catalog.reference.clone() },
                related: Vec::new(),
            });
            continue;
        };
        match load_functions(snapshot, pair) {
            Ok(set) => sets.push((set, pair)),
            Err((refusal, set)) => {
                members.refusals.push(refusal);
                // An incomplete catalog still claims the names it declares.
                sets.extend(set.map(|set| (set, pair)));
            }
        }
    }
    members.refusals.extend(name_collisions(snapshot, &sets));
    members.functions = sets.into_iter().map(|(set, _)| set).collect();
    if let Some(served) = deferral {
        members.deferred = Some(Deferred { sources, served, yaml: deferred_yaml, refusals: OnceLock::new() });
    }
    members
}

/// A prepared `kind: yaml-schema` member, and its list kind when it
/// declares `list-rendering`.
type PreparedYamlKind = (RegisteredDefinition, Option<RegisteredList>);

/// The `kind: yaml-schema` member `member` (its verified `text`, its
/// admitted `rendering`) prepared inside `sources`, or as `served`, with its
/// list kind when it declares one, and the unlisted locations its references
/// resolved to.
fn yaml_kind(
    snapshot: &VerifiedSnapshot,
    sources: &BundleSources,
    member: &BundleMember,
    text: &str,
    rendering: Option<ListRendering>,
    anchor: &FileResolutionContext,
    served: PreparedYamlKinds,
) -> (Result<PreparedYamlKind, Refusal>, Vec<PathBuf>) {
    let texts = |location: &Path| verified_text(snapshot, location);
    let refuse = |at: Option<SourcePosition>, reason: RegistrationReason, message: String| Refusal {
        event: Default::default(),
        code: HOST_REGISTRATION_CODE,
        file: member.location.clone(),
        at,
        member: Some(member.field.clone()),
        message,
        reason,
        related: Vec::new(),
    };
    let (prepared, reads) = resolve_bundle::with(sources, || match served(&member.path) {
        Some(resolved) => Ok(resolved),
        None => prepare_yaml_kind(&member.location, text, rendering.is_some(), anchor),
    });
    let source = RegisteredSource { host: snapshot.host().to_string(), path: member.path.clone(), file: member.location.clone() };
    let sameness = format!("{}\0{}", snapshot.revision(), member.path);
    let kind = match prepared.and_then(|resolved| RegisteredDefinition::new(source.clone(), text, resolved, sameness)) {
        Ok(definition) => rendering
            .map(|rendering| list_kind(&definition, source, rendering))
            .transpose()
            .map_err(|(segments, reason, message)| refuse(locate::field(text, &member.location, &segments), reason, message))
            .map(|list| (definition, list)),
        Err(error) => {
            let site = locate::schema_error(&error, &member.location, &texts);
            Err(Refusal {
                file: site.file,
                at: site.at,
                ..refuse(None, RegistrationReason::YamlKindInvalid, format!("the YAML kind definition does not load: {error}"))
            }
            .with_error(&error))
        }
    };
    (kind, reads.missing)
}

/// The members [`load_embedded_deferred`] recorded, as `served` or prepared
/// as [`prepare_members`] prepares them eagerly.
fn prepare_deferred_kinds(snapshot: &VerifiedSnapshot, deferred: &Deferred, served: PreparedYamlKinds) -> DeferredKinds {
    let context = embedded_context(snapshot);
    let mut prepared = DeferredKinds::default();
    for (path, rendering) in &deferred.yaml {
        let Some(member) = snapshot.files().iter().find(|member| member.path == *path) else { continue };
        let text = member_text(snapshot, member).unwrap_or_default();
        let anchor = anchored_at(&context, &member.location);
        match yaml_kind(snapshot, &deferred.sources, member, text, rendering.clone(), &anchor, served).0 {
            Ok((definition, list)) => {
                prepared.kinds.definitions.push(definition);
                prepared.kinds.lists.extend(list);
            }
            Err(refusal) => prepared.refused.push((path.clone(), snapshot_refusal(related(snapshot, refusal)))),
        }
    }
    prepared
}

/// [`RegisteredHostProfile::deferred_refusals`]: `kinds`' refusals and each
/// declared-type refusal [`prepare_members`] skipped, in its order (members
/// by bundle path, a namespace's declarations after the others). A member
/// whose kind did not prepare has its declarations left unchecked, as there.
fn deferred_refusals(snapshot: &VerifiedSnapshot, deferred: &Deferred, kinds: &DeferredKinds) -> Vec<bundle::SnapshotRefusal> {
    let context = embedded_context(snapshot);
    let texts = |location: &Path| verified_text(snapshot, location);
    let mut files: Vec<&BundleMember> = snapshot.files().iter().collect();
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let mut refusals = Vec::new();
    let mut namespaces: Vec<&str> = Vec::new();
    let check = |member: &BundleMember, refusals: &mut Vec<bundle::SnapshotRefusal>| {
        let text = member_text(snapshot, member).unwrap_or_default();
        let anchor = anchored_at(&context, &member.location);
        if let Err(refusal) = declared_types(&deferred.sources, member, text, &anchor, &texts, &mut Vec::new()) {
            refusals.push(snapshot_refusal(related(snapshot, refusal)));
        }
    };
    for member in files {
        let Some(text) = member_text(snapshot, member) else { continue };
        match member_kind(text, &member.location, snapshot.format_version()).map(|admitted| admitted.kind) {
            Ok(MemberKind::Trigger | MemberKind::Library) => check(member, &mut refusals),
            Ok(MemberKind::YamlSchema) => match kinds.refused.iter().find(|(path, _)| *path == member.path) {
                Some((_, refusal)) => refusals.push(refusal.clone()),
                None => check(member, &mut refusals),
            },
            Ok(MemberKind::Namespace) => namespaces.push(member.path.as_str()),
            Ok(MemberKind::ExpressionSchema) | Err(_) => {}
        }
    }
    for member in snapshot.files().iter().filter(|member| namespaces.contains(&member.path.as_str())) {
        check(member, &mut refusals);
    }
    refusals
}

/// One name a host's catalogs claim: a canonical name, or an alias its facts
/// companion records, and where it is written.
struct Claim<'a> {
    folded: String,
    spelled: String,
    alias_of: Option<String>,
    pair: &'a BundleCompanion,
    file: PathBuf,
    at: Option<SourcePosition>,
}

fn catalog_claim_position(
    loaded: &simplified_schema::yaml_documents::LoadedYaml,
    text: &str,
    name: &str,
) -> Option<SourcePosition> {
    loaded
        .byte_range(&simplified_schema::yaml_documents::locating_problem(&["types".to_string(), name.to_string()]))
        .map(|range| line_column(text, range.start))
}

fn facts_alias_position(text: &str, name: &str, index: usize) -> Option<SourcePosition> {
    let pointer = locate::artifact_pointer(&["functions".to_string(), name.to_string(), "aliases".to_string(), index.to_string()]);
    biscuit_file::data_locations::locate_json(text, &pointer).map(|offset| line_column(text, offset))
}

/// Every canonical name and alias claimed by two of the host's catalogs,
/// compared case-insensitively over the catalogs in bundle-path order: each
/// later claimant is refused at its declaration (a catalog key, or an alias
/// in its companion), with the earliest claim as a related location. A name
/// repeated inside one catalog is that catalog's own failure, judged when it
/// loads; another host's catalogs are never compared.
fn name_collisions(snapshot: &VerifiedSnapshot, sets: &[(HostFunctionSet, &BundleCompanion)]) -> Vec<Refusal> {
    let mut claims: Vec<Claim<'_>> = Vec::new();
    for (set, pair) in sets {
        let catalog_text = member_text(snapshot, &pair.catalog).unwrap_or_default();
        let facts_text = member_text(snapshot, &pair.facts).unwrap_or_default();
        let types = simplified_schema::yaml_documents::load_yaml_document(catalog_text, &pair.catalog.location).ok();
        for name in set.functions.function_names() {
            let at = types.as_ref().and_then(|loaded| catalog_claim_position(loaded, catalog_text, name));
            claims.push(Claim {
                folded: name.to_ascii_lowercase(),
                spelled: name.to_string(),
                alias_of: None,
                pair,
                file: pair.catalog.location.clone(),
                at,
            });
            for (index, alias) in set.functions.aliases(name).unwrap_or_default().iter().enumerate() {
                let at = facts_alias_position(facts_text, name, index);
                claims.push(Claim {
                    folded: alias.to_ascii_lowercase(),
                    spelled: alias.clone(),
                    alias_of: Some(name.to_string()),
                    pair,
                    file: pair.facts.location.clone(),
                    at,
                });
            }
        }
    }
    let describe = |claim: &Claim<'_>| match &claim.alias_of {
        Some(function) => format!("alias `{}` of `{function}` in `{}`", claim.spelled, claim.pair.facts.path),
        None => format!("function `{}` in `{}`", claim.spelled, claim.pair.catalog.path),
    };
    let mut refusals = Vec::new();
    for (index, claim) in claims.iter().enumerate() {
        let Some(first) = claims[..index]
            .iter()
            .find(|earlier| earlier.folded == claim.folded && !std::ptr::eq(earlier.pair, claim.pair))
        else {
            continue;
        };
        refusals.push(Refusal {
            event: Default::default(),
            code: HOST_REGISTRATION_CODE,
            file: claim.file.clone(),
            at: claim.at.clone(),
            member: Some(claim.pair.catalog.field.clone()),
            reason: RegistrationReason::FunctionNameConflict { function: claim.folded.clone() },
            message: format!(
                "the {} claims the name `{}`, which the {} already claims; a host's expression catalogs share one \
                 namespace, compared without letter case",
                describe(claim),
                claim.folded,
                describe(first)
            ),
            related: vec![registration_mark(format!("the earlier {}", describe(first)), first.file.clone(), first.at.clone())],
        }.classified("integration/conflict"));
    }
    refusals
}

/// The bundle boundary applied to every declaration in `member`'s `types`
/// table, used by its export or not
/// ([`simplified_schema::resolve::check_declared_types`] inside the bundle's
/// verified bytes): refused at the authored import or example reference
/// that leaves the bundle or names no listed member, so the whole host is
/// refused with it.
fn declared_types(
    sources: &BundleSources,
    member: &BundleMember,
    text: &str,
    anchor: &FileResolutionContext,
    texts: &locate::Texts<'_>,
    missing: &mut Vec<PathBuf>,
) -> Result<(), Refusal> {
    let (checked, reads) = resolve_bundle::with(sources, || {
        simplified_schema::resolve::check_declared_types(text, &member.location, anchor, crate::markdown::schemas::embedded::SHIPPED_SOURCES)
    });
    missing.extend(reads.missing);
    checked.map(drop).map_err(|error| {
        let site = locate::declared_type_error(&error, &member.location, texts);
        Refusal {
            event: Default::default(),
            code: HOST_REGISTRATION_CODE,
            file: site.file,
            at: site.at,
            member: Some(member.field.clone()),
            message: format!("a declared type does not resolve: {error}"),
            reason: RegistrationReason::DeclaredTypeUnresolved,
            related: Vec::new(),
        }.with_error(&error)
    })
}

/// Every member: `files`, the lifecycle artifact, then each catalog's facts
/// companion.
fn listed(snapshot: &VerifiedSnapshot) -> impl Iterator<Item = &BundleMember> {
    snapshot.members()
}

/// The verified text of the member read from `location`.
fn verified_text<'a>(snapshot: &'a VerifiedSnapshot, location: &Path) -> Option<&'a str> {
    listed(snapshot).find(|member| member.location == location).and_then(|member| member_text(snapshot, member))
}

/// `refusal` reported where its problem is: a problem located in another
/// member (a library a trigger imports) is that member's refusal, and its
/// message names the member that imported it (a facts companion is its
/// catalog's entry, never an import of it). An unlocated problem in a
/// member that is not text is reported at that member's manifest entry.
/// The member the refusal is reported under, and an importer it names,
/// are shown by their display labels when they declare one
/// ([`member_label`]).
fn related(snapshot: &VerifiedSnapshot, refusal: Refusal) -> Labeled {
    let Some(importer) = refusal.member.as_deref().and_then(|field| listed(snapshot).find(|member| member.field == field)) else {
        return Labeled { refusal, label: None };
    };
    let Some(failed) = listed(snapshot).find(|member| member.location == refusal.file) else {
        return Labeled { refusal, label: member_label(snapshot, importer) };
    };
    // A facts companion shares its catalog's `files` entry: a problem in it
    // is that entry's own, not one the catalog imported.
    let refusal = if importer.field == failed.field {
        refusal
    } else {
        let named = member_label(snapshot, importer).unwrap_or_else(|| importer.path.clone());
        let reason = RegistrationReason::Imported { importer: importer.field.clone(), reason: Box::new(refusal.reason.clone()) };
        Refusal {
            member: Some(failed.field.clone()),
            message: format!("imported by `{}` (`{named}`): {}", importer.field, refusal.message),
            reason,
            ..refusal
        }
    };
    let label = member_label(snapshot, failed);
    if refusal.at.is_none() && member_text(snapshot, failed).is_none() {
        return Labeled { refusal: Refusal { file: snapshot.manifest().to_path_buf(), at: failed.at.clone(), ..refusal }, label };
    }
    Labeled { refusal, label }
}

/// `member` as a diagnostic names it beside its path, `name (bundle path)`,
/// when its verified text is a trigger or types-only library declaring a
/// valid `name` ([`simplified_schema::member_envelope::declared_name`]);
/// `None` otherwise, and the path alone is shown.
fn member_label(snapshot: &VerifiedSnapshot, member: &BundleMember) -> Option<String> {
    let name = simplified_schema::member_envelope::declared_name(member_text(snapshot, member)?)?;
    Some(format!("{name} ({})", member.path))
}

fn member_text<'a>(snapshot: &'a VerifiedSnapshot, member: &BundleMember) -> Option<&'a str> {
    std::str::from_utf8(snapshot.member_bytes(&member.path)?).ok()
}

/// What a `files` member is, by its own `kind`, once its envelope passed
/// the structural member admission Claudine's build runs too
/// ([`simplified_schema::member_envelope`]) under the bundle's
/// `format_version`; refused at the value of the field it names, or at the
/// mapping that lacks it when that field is absent.
fn member_kind(text: &str, location: &Path, format_version: u64) -> Result<AdmittedMember, MemberKindRefusal> {
    let loaded = simplified_schema::yaml_documents::load_yaml_document(text, location).map_err(|error| MemberKindRefusal {
        kind: None,
        at: locate::schema_error(&error, location, &|path: &Path| (path == location).then_some(text)).at,
        reason: RegistrationReason::MemberYamlSyntax { parser_message: parser_message(&error) },
        message: format!("the file is not one YAML mapping: {error}"),
    })?;
    admit_member_text_in(text, format_version).map_err(|refusal| {
        let reason = RegistrationReason::MemberEnvelope {
            field: refusal.field.as_ref().map(|field| std::iter::once(field).chain(&refusal.below).cloned().collect::<Vec<_>>().join(".")),
            absent: refusal.absent,
        };
        let segments = refusal.field.map(|field| {
            let mut segments = vec![field];
            segments.extend(refusal.below);
            if refusal.absent {
                segments.pop();
            }
            segments
        });
        let at = segments.and_then(|segments| {
            loaded
                .byte_range(&simplified_schema::yaml_documents::locating_problem(&segments))
                .map(|range| line_column(text, range.start))
        });
        MemberKindRefusal { kind: refusal.kind, at, reason, message: refusal.message }
    })
}

/// The `kind: yaml-schema` member `text`, prepared. A member declaring
/// `list-rendering` (admitted by [`member_kind`]) is judged against the
/// compiled `yaml-schema` definition without that key, which the definition
/// does not declare.
fn prepare_yaml_kind(
    location: &Path,
    text: &str,
    list_rendering: bool,
    anchor: &FileResolutionContext,
) -> Result<simplified_schema::resolve::ResolvedSchema, simplified_schema::SchemaError> {
    let shipped = crate::markdown::schemas::embedded::SHIPPED_SOURCES;
    if !list_rendering {
        return simplified_schema::resolve::prepare_yaml_schema_text(location, text, &[], anchor, shipped);
    }
    let document = simplified_schema::parse_standalone_schema_document_setting_aside(text, location, &[LIST_RENDERING_KEY])?
        .ok_or_else(|| simplified_schema::SchemaError::NotASchemaDocument {
            path: location.to_path_buf(),
            reason: simplified_schema::NotSchemaReason::NoSchemaProperty,
            site: None,
        })?;
    simplified_schema::resolve::prepare_standalone_yaml_schema(document, &[], anchor, shipped)
}

/// The list kind `definition` declares with `rendering`, once the checks
/// that need its prepared `$schema` hold: it claims exactly one kind, and
/// its root declares `rows-property` with a list arm. Else the member
/// segments to refuse at and why.
fn list_kind(
    definition: &RegisteredDefinition,
    source: RegisteredSource,
    rendering: ListRendering,
) -> Result<RegisteredList, (Vec<String>, RegistrationReason, String)> {
    let at = |segments: &[&str]| segments.iter().map(|segment| (*segment).to_string()).collect::<Vec<_>>();
    let kinds = definition.definition().kinds();
    let [kind] = kinds else {
        let claimed = kinds.iter().map(|kind| format!("`{kind}`")).collect::<Vec<_>>().join(", ");
        let kinds = kinds.iter().map(ToString::to_string).collect();
        return Err((
            at(&[LIST_RENDERING_KEY]),
            RegistrationReason::ListRenderingKinds { kinds },
            format!("a definition with `{LIST_RENDERING_KEY}` claims exactly one kind; this one claims {claimed}"),
        ));
    };
    let rows = &rendering.rows_property;
    let schema = &definition.definition().resolved().json_schema;
    let declared = property_schemas(schema, schema, rows);
    if declared.is_empty() {
        return Err((
            at(&[LIST_RENDERING_KEY, "rows-property"]),
            RegistrationReason::RowsPropertyUndeclared { rows_property: rows.clone() },
            format!("`rows-property` names `{rows}`, which the definition's `$schema` does not declare"),
        ));
    }
    if !declared.iter().any(|property| admits_array(schema, property, 0)) {
        return Err((
            at(&[LIST_RENDERING_KEY, "rows-property"]),
            RegistrationReason::RowsPropertyNotList { rows_property: rows.clone() },
            format!("`rows-property` names `{rows}`, which the definition's `$schema` does not declare as a list"),
        ));
    }
    Ok(RegisteredList { source, kind: kind.clone(), rendering: Arc::new(rendering) })
}

/// Every lowered schema `schema` (rooted at `root`) gives its property
/// `key`: directly, and through each `allOf`/`anyOf`/`oneOf` arm and local
/// `$ref`.
fn property_schemas<'a>(root: &'a serde_json::Value, schema: &'a serde_json::Value, key: &str) -> Vec<&'a serde_json::Value> {
    fn walk<'a>(root: &'a serde_json::Value, schema: &'a serde_json::Value, key: &str, depth: usize, found: &mut Vec<&'a serde_json::Value>) {
        if depth > 32 {
            return;
        }
        let schema = local_target(root, schema).unwrap_or(schema);
        if let Some(property) = schema.get("properties").and_then(|properties| properties.get(key)) {
            found.push(property);
        }
        for combinator in ["allOf", "anyOf", "oneOf"] {
            for arm in schema.get(combinator).and_then(serde_json::Value::as_array).into_iter().flatten() {
                walk(root, arm, key, depth + 1, found);
            }
        }
    }
    let mut found = Vec::new();
    walk(root, schema, key, 0, &mut found);
    found
}

/// Whether the lowered `schema` (rooted at `root`) admits an array: its
/// `type` names `array`, or one of its arms or its local `$ref` target does.
fn admits_array(root: &serde_json::Value, schema: &serde_json::Value, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    if let Some(target) = local_target(root, schema)
        && admits_array(root, target, depth + 1)
    {
        return true;
    }
    let typed = match schema.get("type") {
        Some(serde_json::Value::String(name)) => name == "array",
        Some(serde_json::Value::Array(names)) => names.iter().any(|name| name == "array"),
        _ => false,
    };
    typed
        || ["allOf", "anyOf", "oneOf"].iter().any(|combinator| {
            schema
                .get(*combinator)
                .and_then(serde_json::Value::as_array)
                .is_some_and(|arms| arms.iter().any(|arm| admits_array(root, arm, depth + 1)))
        })
}

/// The `#/$defs/<name>` target of `schema`'s `$ref`, when it is one.
fn local_target<'a>(root: &'a serde_json::Value, schema: &serde_json::Value) -> Option<&'a serde_json::Value> {
    let name = schema.get("$ref")?.as_str()?.strip_prefix("#/$defs/")?;
    root.get("$defs")?.get(name)
}

/// A member [`member_kind`] refused: the kind its `kind` named, when it
/// named one, and where and why.
struct MemberKindRefusal {
    kind: Option<MemberKind>,
    at: Option<SourcePosition>,
    reason: RegistrationReason,
    message: String,
}

/// The YAML parser's own message in `error`; `None` when the refusal is not
/// the parser's, since this crate's wording of it is never a quotation.
fn parser_message(error: &simplified_schema::SchemaError) -> Option<String> {
    match error {
        simplified_schema::SchemaError::SchemaDocument { parser_message, .. } => parser_message.clone(),
        _ => None,
    }
}

/// A refusal's position in the member it is about, why, and its wording.
type LocatedMessage = (Option<SourcePosition>, RegistrationReason, String);

/// The display name of the types-only library `text`, once it proved to be
/// one: `kind: schema` with a non-empty `types` table and no `$schema`; else
/// where and why it is not.
fn library(text: &str, location: &Path) -> Result<Option<String>, LocatedMessage> {
    let at = |field: &str| locate::field(text, location, &[field.to_string()]);
    let document = simplified_schema::parse_standalone_schema_document(text, location)
        .map_err(|error| {
            let site = locate::schema_error(&error, location, &|path: &Path| (path == location).then_some(text));
            let (cause, parser_message, grammar) = schema_cause(&error);
            (site.at, RegistrationReason::LibraryInvalid { cause, parser_message, grammar }, format!("the type library is invalid: {error}"))
        })?
        .ok_or_else(|| (None, RegistrationReason::NotASchemaDocument, "the file is not a schema document".to_string()))?;
    if document.exports_schema {
        return Err((
            at("$schema"),
            RegistrationReason::LibraryDeclaresSchema,
            "a registered `kind: schema` file is a types-only library; it may not declare `$schema`".to_string(),
        ));
    }
    if document.named_types().is_none_or(|types| types.properties.is_empty() && types.pattern_keys.is_empty()) {
        return Err((
            at("types"),
            RegistrationReason::LibraryWithoutTypes,
            "a registered type library must declare a non-empty `types` table".to_string(),
        ));
    }
    Ok(document.name)
}

fn label(name: &str, member: &BundleMember, text: &str) -> Label {
    let at = simplified_schema::yaml_documents::load_yaml_document(text, &member.location).ok().and_then(|loaded| {
        loaded.byte_range(&simplified_schema::yaml_documents::locating_problem(&["name".to_string()])).map(|range| line_column(text, range.start))
    });
    Label { name: name.to_string(), member: member.field.clone(), file: member.location.clone(), at }
}

/// One refusal per file whose `name` another file of the registration also
/// declares, at that file's `name`.
fn duplicate_labels(labels: &[Label]) -> Vec<Refusal> {
    labels
        .iter()
        .filter_map(|label| {
            let others: Vec<String> = labels
                .iter()
                .filter(|other| other.name == label.name && other.file != label.file)
                .map(|other| format!("`{}`", other.file.display()))
                .collect();
            (!others.is_empty()).then(|| Refusal {
                event: Default::default(),
                code: HOST_REGISTRATION_CODE,
                file: label.file.clone(),
                at: label.at.clone(),
                member: Some(label.member.clone()),
                message: format!("the name `{}` is also declared by {}; names are unique within a registration", label.name, others.join(", ")),
                reason: RegistrationReason::DuplicateName { declared_name: label.name.clone() },
                related: Vec::new(),
            }.classified("integration/conflict"))
        })
        .collect()
}

/// The lifecycle artifact, checked against `catalog`.
fn load_lifecycle(snapshot: &VerifiedSnapshot, catalog: &PreparedCatalog) -> Result<(PathBuf, HostLifecycleProfile), Refusal> {
    let member = snapshot.lifecycle();
    let refuse = |reason: RegistrationReason, message: String| Refusal {
        event: Default::default(),
        code: HOST_REGISTRATION_CODE,
        file: member.location.clone(),
        at: None,
        member: Some(member.field.clone()),
        message,
        reason,
        related: Vec::new(),
    };
    let artifact = match member_text(snapshot, member) {
        Some(text) => FactsArtifact::Text(text),
        None => FactsArtifact::Unreadable("the file is not UTF-8 text"),
    };
    let lifecycle =
        HostLifecycleProfile::from_artifact_located(Arc::clone(&catalog.catalog), &catalog.hash, &member.location, artifact)
            .map_err(|(message, site)| Refusal {
                at: member_text(snapshot, member).and_then(|text| locate::artifact(text, site.as_ref())),
                ..refuse(RegistrationReason::LifecycleArtifactInvalid, message)
            })?;
    // The reader checks a root's syntax and reserved names, and `host_globals`
    // only when `global_catalog` attaches the catalog; registration admits a
    // root only when Darkmatter or one of the host's namespaces declares it.
    if let Some(text) = member_text(snapshot, member)
        && let Some((segments, root)) = host_profile::undeclared_root(text, &catalog.catalog)
    {
        let at = simplified_schema::yaml_documents::load_yaml_document(text, &member.location).ok().and_then(|loaded| {
            loaded
                .byte_range(&simplified_schema::yaml_documents::locating_problem(&segments))
                .map(|range| line_column(text, range.start))
        });
        return Err(Refusal {
            at,
            message: format!(
                "the lifecycle artifact `{}` binds `{root}` at `{}`, which neither Darkmatter nor any namespace of the host's catalog declares",
                member.location.display(),
                simplified_schema::yaml_documents::pointer_string(&segments)
            ),
            ..refuse(RegistrationReason::LifecycleRootUndeclared { root: root.to_string() }, String::new())
        });
    }
    let recorded = lifecycle.registry().host();
    if recorded != snapshot.host() {
        return Err(Refusal {
            event: Default::default(),
            code: HOST_REGISTRATION_CODE,
            file: snapshot.manifest().to_path_buf(),
            at: snapshot.host_position().cloned(),
            member: Some("host".to_string()),
            reason: RegistrationReason::LifecycleHostMismatch { host: snapshot.host().to_string(), recorded: recorded.to_string() },
            message: format!(
                "the manifest names host `{}`, but its lifecycle artifact `{}` records host `{recorded}`",
                snapshot.host(),
                member.location.display()
            ),
            related: Vec::new(),
        });
    }
    Ok((member.location.clone(), lifecycle))
}

/// One expression catalog's analysis-only set, from verified bytes: the
/// catalog read by the authored catalog reader, its facts from the derived
/// companion, every function complete. A refusal carries the set when the
/// catalog and its facts read but a function is incomplete, so its names
/// still take part in the host's name check.
fn load_functions(snapshot: &VerifiedSnapshot, pair: &BundleCompanion) -> Result<HostFunctionSet, (Refusal, Option<HostFunctionSet>)> {
    let refuse = |member: &BundleMember, reason: RegistrationReason, message: String| Refusal {
        event: Default::default(),
        code: HOST_REGISTRATION_CODE,
        file: member.location.clone(),
        at: None,
        member: Some(member.field.clone()),
        message,
        reason,
        related: Vec::new(),
    };
    let text = member_text(snapshot, &pair.catalog).ok_or_else(|| {
        (refuse(&pair.catalog, RegistrationReason::MemberNotUtf8, "the expression catalog is not UTF-8 text".to_string()), None)
    })?;
    let catalog = HostFunctionCatalog::load(text, &pair.catalog.location).map_err(|error| {
        let refusal = Refusal {
            at: error.span().map(|span| line_column(text, span.start)),
            related: error.related().iter().map(|related| catalog_related(snapshot, related)).collect(),
            ..refuse(&pair.catalog, catalog_invalid(error.schema_error()), format!("the expression catalog does not load: {error}"))
        };
        (refusal, None)
    })?;
    let facts = member_text(snapshot, &pair.facts);
    let artifact = match facts {
        Some(facts) => FactsArtifact::Text(facts),
        None => FactsArtifact::Unreadable("the file is not UTF-8 text"),
    };
    let (set, sites) = analysis_only_sited(catalog, &pair.facts.location, artifact)
        .map_err(|error| (refuse(&pair.catalog, RegistrationReason::FactsInvalid, error.to_string()), None))?;
    let set = HostFunctionSet {
        bundle_path: pair.catalog.path.clone(),
        catalog: pair.catalog.location.clone(),
        facts: pair.facts.location.clone(),
        functions: set,
    };
    let incomplete = set.functions.incomplete_functions();
    if let Some((function, _)) = incomplete.first() {
        let reasons: Vec<String> = incomplete.iter().map(|(name, reason)| format!("`{name}`: {reason}")).collect();
        let functions = incomplete
            .iter()
            .map(|(name, _)| IncompleteFunction {
                name: (*name).to_string(),
                cause: sites.causes.get(*name).map_or("artifact_malformed", |cause| cause.token()),
                pointer: match sites.failures.get(*name) {
                    Some(ReasonSite::Field(segments)) => Some(locate::artifact_pointer(segments)),
                    _ => None,
                },
            })
            .collect();
        let reason = RegistrationReason::FunctionsIncomplete { functions };
        let mut refusal = refuse(&pair.facts, reason, format!("its functions are incomplete: {}", reasons.join("; ")));
        if let Some(conflict) = sites.conflict {
            let mark = |site| facts_name_mark(snapshot, pair, text, facts.unwrap_or_default(), site);
            let (file, at, _) = mark(conflict.later);
            let (earlier_file, earlier_at, message) = mark(conflict.earlier);
            refusal.file = file;
            refusal.at = at;
            refusal.related.push(registration_mark(message, earlier_file, earlier_at));
            refusal = refusal.classified("integration/conflict");
        } else {
            refusal.at = facts.and_then(|facts| locate::artifact(facts, sites.failures.get(*function)));
        }
        return Err((refusal, Some(set)));
    }
    Ok(set)
}

/// A member's type-grammar verdict as `integration/malformed` declares it:
/// the schema family's grammar facts, with `name` and `other` renamed because
/// that template already uses both for the member.
fn member_grammar_facts(fault: &simplified_schema::GrammarFault) -> impl Iterator<Item = (&'static str, serde_json::Value)> {
    crate::user_events::document_schema::grammar_facts(fault).into_iter().map(|(name, value)| {
        (match name { "name" => "grammar_name", "other" => "grammar_other", other => other }, value)
    })
}

/// The reason token of the typed schema error behind a member's refusal,
/// the YAML or JSON parser's words when it quotes them, and the type
/// grammar's verdict when a type string is what failed.
pub(super) fn schema_cause(
    error: &simplified_schema::SchemaError,
) -> (String, Option<String>, Option<Box<simplified_schema::GrammarFault>>) {
    let facts = crate::user_events::document_schema::schema_facts(error);
    let text = |name: &str| facts.get(name).and_then(serde_json::Value::as_str).map(str::to_string);
    (
        text("reason").unwrap_or_else(|| "schema_document".to_string()),
        text("parser_message"),
        error.grammar_fault().cloned().map(Box::new),
    )
}

fn catalog_invalid(error: &simplified_schema::SchemaError) -> RegistrationReason {
    let (cause, parser_message, grammar) = schema_cause(error);
    let catalog = match error {
        simplified_schema::SchemaError::CallableCatalog { fault, .. } => Some(fault.clone()),
        _ => None,
    };
    RegistrationReason::CatalogInvalid { cause, parser_message, grammar, catalog }
}

/// Maps a claim to the bytes that authored it, including a built-in's
/// declaration, which is always available from its embedded source.
fn facts_name_mark(
    snapshot: &VerifiedSnapshot,
    pair: &BundleCompanion,
    catalog: &str,
    facts: &str,
    site: FactsNameSite,
) -> (PathBuf, Option<SourcePosition>, String) {
    match site {
        FactsNameSite::Canonical(name) => {
            let file = pair.catalog.location.clone();
            let at = simplified_schema::yaml_documents::load_yaml_document(catalog, &file)
                .ok()
                .and_then(|loaded| catalog_claim_position(&loaded, catalog, &name));
            (file, at, format!("the function `{name}` is declared here"))
        }
        FactsNameSite::Alias { owner, index } => (
            pair.facts.location.clone(),
            facts_alias_position(facts, &owner, index),
            format!("the alias of `{owner}` is declared here"),
        ),
        FactsNameSite::BuiltIn(name) => {
            let related = builtin_name_related(name);
            let at = catalog_related_position(snapshot, &related);
            (related.file, at, related.message)
        }
    }
}

fn catalog_related_position(snapshot: &VerifiedSnapshot, related: &simplified_schema::errors::CatalogRelated) -> Option<SourcePosition> {
    let span = related.span.as_ref()?;
    let text = embedded_catalog_source(&related.file).or_else(|| verified_text(snapshot, &related.file))?;
    Some(line_column(text, span.start))
}

fn catalog_related(snapshot: &VerifiedSnapshot, related: &simplified_schema::errors::CatalogRelated) -> RegistrationRelated {
    registration_mark(related.message.clone(), related.file.clone(), catalog_related_position(snapshot, related))
}

fn registration_mark(message: String, file: PathBuf, at: Option<SourcePosition>) -> RegistrationRelated {
    RegistrationRelated {
        message,
        file,
        line: at.as_ref().map(|at| at.line),
        column: at.as_ref().map(|at| at.column),
        line_prefix: at.map(|at| at.line_prefix),
    }
}

/// The registered trigger `member`, read from `texts` (which serve every
/// verified member, so a refusal in a file it imports is located there),
/// its payload resolved from its own folder inside the bundle and its
/// conditions admitted against `owned`.
fn load_trigger(
    member: &BundleMember,
    anchor: &FileResolutionContext,
    context: &FileResolutionContext,
    owned: &BTreeSet<String>,
    embedded: Option<&str>,
    prepared: &dyn Fn(&str) -> Option<ResolvedPayload>,
    texts: &locate::Texts<'_>,
) -> Result<RegisteredTrigger, Refusal> {
    let path = &member.location;
    let text = texts(path).unwrap_or_default();
    let refuse = |code: &'static str, at: Option<SourcePosition>, reason: RegistrationReason, message: String| Refusal {
        event: Default::default(),
        code,
        file: path.clone(),
        at,
        member: Some(member.field.clone()),
        message,
        reason,
        related: Vec::new(),
    };
    let text: Arc<str> = Arc::from(text);
    let envelope: TriggerEnvelope = match parse_trigger_envelope_from_str(&text) {
        Ok(Some(envelope)) => envelope,
        Ok(None) => {
            let message = "the file is not a schema trigger (`kind: schema-trigger`)".to_string();
            return Err(refuse(HOST_REGISTRATION_CODE, None, RegistrationReason::NotASchemaTrigger, message));
        }
        Err(error) => {
            let at = locate::schema_error(&error, path, &|location: &Path| (location == path).then_some(&*text)).at;
            let message = format!("the trigger is invalid: {error}");
            return Err(refuse(HOST_REGISTRATION_CODE, at, RegistrationReason::TriggerInvalid, message).with_error(&error));
        }
    };
    let locate = |segments: &[&str]| {
        let segments: Vec<String> = segments.iter().map(|segment| (*segment).to_string()).collect();
        simplified_schema::yaml_documents::load_yaml_document(&text, path).ok().and_then(|loaded| {
            loaded
                .byte_range(&simplified_schema::yaml_documents::locating_problem(&segments))
                .map(|range| line_column(&text, range.start))
        })
    };
    let identifying = if envelope.registration_mode == simplified_schema::triggers::RegistrationMode::Additive {
        // An additive layer applies under every host, `md` included, so it
        // may not retype a key `md` owns: a baseline property, a lifecycle
        // event, or a global.
        let owned_key = envelope
            .payload
            .as_ref()
            .and_then(serde_yaml_ng::Value::as_mapping)
            .into_iter()
            .flat_map(serde_yaml_ng::Mapping::keys)
            .filter_map(serde_yaml_ng::Value::as_str)
            .find(|key| owned.contains(*key));
        if let Some(key) = owned_key {
            return Err(refuse(
                HOST_REGISTRATION_CODE,
                locate(&["$schema", key]),
                RegistrationReason::AdditiveOwnedKey { key: key.to_string() },
                format!("the additive trigger declares `{key}`, which `md` owns; an additive layer may only type keys no host owns"),
            ));
        }
        None
    } else {
        Some(admit_identifying_trigger(&envelope.conditions, owned).map_err(|refusal| {
            refuse(
                HOST_IDENTIFY_TOO_BROAD_CODE,
                locate(&["match"]),
                RegistrationReason::IdentifyTooBroad,
                format!("the trigger could match a document `md` owns, so it cannot identify the host: {refusal}"),
            )
        })?)
    };
    let mut trigger = LoadedTrigger::from_file(path.clone(), Arc::clone(&text), envelope, context.base_dir().to_path_buf());
    // A registered trigger is its own source: its payload resolves from its
    // file, never through the document's schema roots. It may be a root
    // union, which the host's checked layer owns.
    let mut payload = match prepared(&member.path) {
        Some(payload) => payload,
        None => resolve_registered_trigger_payload(&trigger, anchor, crate::markdown::schemas::embedded::SHIPPED_SOURCES).map_err(
            |error| {
                let site = locate::schema_error(&error, path, texts);
                Refusal {
                    file: site.file,
                    ..refuse(HOST_REGISTRATION_CODE, site.at, RegistrationReason::TriggerPayloadInvalid, format!("the trigger's payload does not load: {error}"))
                }.with_error(&error)
            },
        )?,
    };
    // An embedded trigger resolved from its virtual path; from here on it is
    // known by its bundle identity, never as a file.
    // Its payload's dependency and probe paths are virtual too: nothing on
    // disk can change an embedded payload, so none is kept.
    if let Some(bundle) = embedded {
        trigger.source = simplified_schema::triggers::TriggerSource::Embedded { bundle: bundle.to_string(), name: member.path.clone() };
        payload.dependencies.clear();
        payload.searched.clear();
    }
    Ok(RegisteredTrigger { trigger, payload, bundle_path: member.path.clone(), location: path.clone(), identifying })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_name_list_items_by_index() {
        assert_eq!(field(&["lifecycle"]), "lifecycle");
        assert_eq!(field(&["files", "1"]), "files[1]");
        assert_eq!(field(&["digests", "./a.yaml"]), "digests../a.yaml");
    }

    #[test]
    fn a_profile_is_shareable_across_threads() {
        fn shareable<T: Send + Sync>() {}
        shareable::<RegisteredHostProfile>();
        shareable::<LoadedRegistrations>();
    }
}
