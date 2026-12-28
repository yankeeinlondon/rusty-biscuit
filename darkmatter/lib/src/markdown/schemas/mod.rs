//! Darkmatter's schema host: document-, trigger-, and composition-aware
//! schema work for Markdown frontmatter.
//!
//! The SimplifiedSchema language itself (grammar, named-type resolution,
//! conversion, JSON Schema lowering, validator caching) is the
//! [`simplified_schema`] crate's, and callers import its types from there.
//! This module adds Darkmatter's policy around it: the shipped baseline,
//! schema roots and trigger discovery, the effective schema of a document
//! ([`DarkmatterSchemas`], [`EffectiveSchema`]), pending and deferred values,
//! eager-file normalization, and the `md schema` surfaces.
//!
//! ## Module layout
//!
//! - [`resolve`] — `$schema` resolution with Darkmatter's shipped schema
//!   documents (`Name@darkmatter:<stem>`).
//! - [`catalog`] and [`roots`] — the global catalog and schema search roots.
//! - [`triggers`] — schema-trigger discovery, matching, and payloads.
//! - [`rewrite`] — eager-`file` value normalization: rewrites a present
//!   `file(eager)`-typed value to its document-relative resolved path after
//!   validation accepts it.
//! - [`about`] — typed descriptor catalog that backs `md schema about`.
//! - [`detect`], [`clean`], [`completion`] — `md schema detect`, frontmatter
//!   cleanup, and editor completion.
//!
//! ## Example
//!
//! ```ignore
//! use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context};
//! use darkmatter::markdown::schemas::DarkmatterSchemas;
//! use darkmatter::markdown::Markdown;
//!
//! let context = build_resolution_context(&RequestSnapshot::new("/work/blog"))?;
//! let md = Markdown::try_from(std::path::Path::new("/work/blog/post.md"))?;
//! let api = DarkmatterSchemas::new(context);
//! let report = api.validate(&md)?;
//! assert!(report.valid);
//! ```
//!
//! See `darkmatter/features/2026-05-11-schemas/spec.md` for the full
//! specification.
//!

pub mod about;
mod builtin_namespaces;
pub mod catalog;
mod bound_operands;
mod call_refusal;
pub mod clean;
pub(crate) mod coerce;
pub mod completion;
pub mod detect;
mod frontmatter_shape;
mod isolated;
mod observed;
pub mod resolve;
pub mod rewrite;
mod schema_files;
pub mod shipped;
pub mod slots;
pub mod triggers;
pub mod yaml_documents;
mod positions;
pub(crate) mod prompt_arms;
mod prompt_validation;
pub use prompt_validation::{LocatedRequiredProperty, PromptValidation, PromptView, ReferencedSite};
mod preparation_memo;
pub use preparation_memo::observe_preparations;
pub(crate) mod embedded;

use simplified_schema::{
    phase, scope, simplified, timings, validate,
};

use std::sync::OnceLock;
use std::{
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use jsonschema::Validator;
use serde_json::Value;

use crate::markdown::{Markdown, compose::ComposeSource};

pub use about::{
    ALPHANUMERIC_OPTION_DESCRIPTORS, AlphanumericOptionDescriptor, alphanumeric_option_descriptors,
    BlockConstraintDescriptor, block_constraint_descriptors,
    schema_type_descriptor, CoercionRuleDescriptor, InlineObjectRuleDescriptor, MatchSafeConstraintDescriptor,
    SchemaConstraintDescriptor, SchemaShapeDescriptor, SchemaTypeDescriptor,
    TriggerGrammarDescriptor, ValidationBehaviorDescriptor, coercion_rule_descriptors,
    inline_object_rule_descriptors, schema_constraint_descriptors, schema_shape_descriptors,
    schema_type_descriptors, validation_behavior_descriptors, match_safe_constraint_descriptors,
    trigger_grammar_descriptors,
};
use simplified_schema::{
    AppliedDefault, JsonPointer, SchemaAdvisory, SchemaError, SchemaOrigin, SchemaOriginMap, SchemaPhase, ValidationProblem, ValidationProblemCode, ValidationProblemKind, authored_node_at,
};
pub use call_refusal::LifecycleCallRefusal;
pub use completion::{CompletionKind, CompletionSuggestion};
pub use clean::{
    CleanBaselineSchema, CleanSchemaConfig, CleanSchemaContext, SchemaCleanAnalysis,
    analyze_frontmatter, schema_result_set_identical,
};
pub use detect::{
    DetectOptions, detect_from_document, detect_schema,
    detect_schema_with_contexts, schema_to_yaml,
};
pub use frontmatter_shape::effective_property_shape;
pub use isolated::{darkmatter_baseline_isolated_keys, isolated_keys_in_json, isolated_keys_in_root};
pub use observed::{DeferReason, ObservedValidation, ObservedVerdict};
pub use rewrite::NormalizationOutcome;
use simplified::{
    DefKey, Definition, DefinitionOuter, DefinitionTable, PropertyAtom, PropertyDef, SchemaShape, SchemaRoot, SimplifiedType, TypeExpr, to_json_schema_with_definitions,
};
pub use yaml_documents::{CALLABLE_CATALOG_CODE, Route, YamlContract, YamlOutcome, YamlValidation, kind_host, shipped_kind_registry};
pub use triggers::{scan, scan_with_embedded};

/// Darkmatter's reserved shipped namespace (`Name@darkmatter:<stem>`) over
/// its compiled-in partials and the schemas they import: what a caller passes to a
/// [`simplified_schema`] entry point that takes
/// [`ShippedSources`](simplified_schema::embedded::ShippedSources) to resolve
/// exactly as Darkmatter does.
#[must_use]
pub fn shipped_sources() -> simplified_schema::embedded::ShippedSources {
    embedded::SHIPPED_SOURCES
}
use simplified_schema::embedded::EmbeddedSchemaBundle;
use simplified_schema::triggers::{self as library_triggers, TriggerOrigin, TriggerSource};
use simplified_schema::yaml_documents::KindRegistry;
use simplified_schema::{
    ValidationStage, ValidationTimings,
};
use simplified_schema::{
    PositionMap, ValidatorCache,
};
use positions::ProblemPositions;

use shipped::ShippedBaseline;

/// The runtime baseline: the accepted shipped artifact's, or
/// [`baseline_from_sources`].
fn shipped_baseline() -> &'static ShippedBaseline {
    shipped::registry().baseline()
}

/// The runtime baseline prepared from the embedded table and lowered, once
/// per process: the fallback when the shipped artifact was refused.
pub(crate) fn baseline_from_sources() -> &'static ShippedBaseline {
    static BASELINE: std::sync::OnceLock<ShippedBaseline> = std::sync::OnceLock::new();
    BASELINE.get_or_init(|| {
        crate::note_work!(ShippedRuntimePreparation);
        let (schema, definitions) = catalog::GlobalCatalog::darkmatter_from_sources()
            .baseline()
            .expect("Darkmatter's catalog declares `fm`");
        let json_schema = to_json_schema_with_definitions(&schema, &definitions)
            .unwrap_or_else(|error| panic!("the embedded baseline schema must lower: {error}"));
        let digest = simplified_schema::SchemaDigest::canonical(&json_schema);
        ShippedBaseline { schema, definitions, json_schema: Arc::new(json_schema), digest }
    })
}

/// [`darkmatter_base_schema`]'s definition-free form resolved from the
/// embedded table, once per process: the fallback when the shipped artifact
/// was refused.
pub(crate) fn inline_baseline_from_sources() -> &'static SchemaRoot {
    static INLINE_BASELINE: std::sync::OnceLock<SchemaRoot> = std::sync::OnceLock::new();
    INLINE_BASELINE.get_or_init(|| {
        crate::note_work!(ShippedRuntimePreparation);
        builtin_namespaces::inline_baseline(simplified_schema::shipped::PreparationMode::Runtime)
            .unwrap_or_else(|error| panic!("the embedded baseline must resolve inline: {error}"))
    })
}

/// The runtime baseline with the shared definitions its references point
/// into: the form validation lowers ([`darkmatter_base_json_schema`]).
pub(crate) fn darkmatter_shared_baseline() -> (&'static SchemaRoot, &'static Arc<DefinitionTable>) {
    let baseline = shipped_baseline();
    (&baseline.schema, &baseline.definitions)
}

fn darkmatter_base_schema_ref() -> &'static SchemaRoot {
    shipped::registry().inline_baseline()
}

fn darkmatter_base_json_schema_arc() -> &'static Arc<Value> {
    &shipped_baseline().json_schema
}

/// Returns the Darkmatter baseline frontmatter schema as a [`SchemaRoot`].
///
/// The baseline is the resolved `fm` namespace,
/// `darkmatter/registration/fm.yaml`, compiled into the library with the
/// partials it imports ([`catalog::GlobalCatalog::darkmatter`]). Its imports,
/// such as `content_policy`'s Content Policy types, resolve against the other
/// compiled-in schema documents, never the disk.
///
/// The result carries no definition table: every acyclic named type is
/// expanded at each of its uses. The catalog declaration and the lowered
/// baseline ([`darkmatter_base_json_schema`]) store each structured type the
/// baseline reaches once instead; both forms validate
/// alike. It comes from the shipped artifact ([`shipped`]), or is prepared
/// at first call and cached when that artifact was refused.
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::schemas::darkmatter_base_schema;
///
/// let schema = darkmatter_base_schema();
/// ```
///
/// ## Panics
///
/// Panics if the compiled-in baseline or a schema it imports cannot be
/// prepared. This is a library bug, not an author error.
pub fn darkmatter_base_schema() -> SchemaRoot {
    darkmatter_base_schema_ref().clone()
}

/// Returns the Darkmatter baseline frontmatter schema as a compiled Draft
/// 2020-12 JSON Schema value.
///
/// The result is the baseline as the shipped artifact holds it lowered (or,
/// when that artifact was refused, lowered once and cached), with each structured
/// type it reaches emitted once under its root `$defs`;
/// [`darkmatter_base_schema`] is the same baseline with those types expanded,
/// and it validates alike. Each call returns an independent owned value;
/// callers that only need to read the schema can use
/// [`darkmatter_base_json_schema_ref`] instead.
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::schemas::darkmatter_base_json_schema;
///
/// let json = darkmatter_base_json_schema();
/// assert_eq!(json.get("type").and_then(|v| v.as_str()), Some("object"));
/// ```
///
/// ## Panics
///
/// Panics if the compiled-in baseline or a schema it imports cannot be
/// prepared and lowered. This is a library bug, not an author error.
pub fn darkmatter_base_json_schema() -> Value {
    darkmatter_base_json_schema_ref().clone()
}

/// Borrows the process-cached Darkmatter baseline JSON Schema.
///
/// This accessor avoids cloning the schema for read-only use. Call
/// [`darkmatter_base_json_schema`] when an independently owned, mutable value
/// is required.
///
/// ## Panics
///
/// Panics if the compiled-in baseline or a schema it imports cannot be
/// prepared and lowered. This is a library bug, not an author error.
pub fn darkmatter_base_json_schema_ref() -> &'static Value {
    darkmatter_base_json_schema_arc().as_ref()
}

/// Top-level entry point for the schemas subsystem.
///
/// Holds the request's file-resolution context, optional baseline schema
/// configuration, optional schema-trigger configuration, and the process-wide
/// validator cache so repeated validations against the same effective schema
/// reuse the compiled `jsonschema::Validator`.
///
/// [`DarkmatterSchemas::new`] is deterministic and **never** scans disk. Its
/// context resolves every file value and `$schema` reference; a document with
/// no path of its own is anchored at the context's `cwd`.
/// Trigger-schema discovery is opt-in via [`Self::with_trigger_discovery`] or
/// [`Self::with_trigger_registry`], and either also enables bare-name lookup
/// in the schema roots; [`Self::with_schema_root_lookup`] enables that lookup
/// without triggers. Implicit CWD-based discovery is forbidden —
/// validation behavior must never depend silently on the process working
/// directory.
#[derive(Clone)]
pub struct DarkmatterSchemas {
    baseline: Option<BaselineSchema>,
    cache: ValidatorCache,
    triggers: Option<library_triggers::TriggerRegistry>,
    /// The searched schema roots [`Self::with_schema_root_lookup`] installed,
    /// for bare-name lookup when no trigger registry supplies its own.
    schema_roots: Option<Vec<PathBuf>>,
    /// Bundles [`Self::with_trigger_discovery`] appends after the roots.
    embedded_bundles: Vec<EmbeddedSchemaBundle>,
    file_resolution_context: biscuit_file::FileResolutionContext,
    /// The YAML document kinds [`Self::validate_yaml_document`] selects from;
    /// built per call when `None`.
    kind_registry: Option<Arc<KindRegistry>>,
    /// The session a template layer resolves through; without one a template
    /// is [`SchemaError::UnresolvedSlots`].
    slot_session: Option<Arc<slots::SlotSession>>,
    /// Use only a snapshot the session already pinned (a pass that must not
    /// read anything a slot names).
    slot_pins_only: bool,
    /// The request's registered hosts: the host that identifies a document
    /// layers its matching triggers under the schema roots' triggers.
    registered_hosts: Option<Arc<crate::config::registration::RegisteredHosts>>,
}

use simplified_schema::prepared::{CompiledValidators, wrapped_root_arms};
use simplified_schema::{LayerRole, LayeredIdentity, SchemaDigest};
use simplified_schema::validate::SHARED_VALIDATOR_CACHE;

/// The process-wide validator cache, judging error records against their
/// codes' contracts.
fn document_validator_cache() -> ValidatorCache {
    SHARED_VALIDATOR_CACHE.clone().with_record_check(crate::user_events::contracts::record_check())
}

/// Benchmarking seam: empties the process-wide schema caches so the next
/// validation does its schema work cold.
///
/// Cleared: the shared, conversion, completion-alternative, and
/// example-target validator caches; the conversion-plan, format-validator,
/// example-artifact, emitted-pattern, and named-type parse caches; the
/// trigger payload and embedded-trigger memos; the trigger merge, layer phase projection, phase
/// derivation, and root-arm memos; the schema-slot resolution cache; and the calling thread's trigger-matcher regex cache. Compiled-in
/// data is kept: the shipped artifact registries (Darkmatter's baseline,
/// global catalog, kind definitions, and function catalogs, and the
/// library's envelope definitions) and the per-item preparations a refused
/// artifact falls back to.
///
/// Never call it from production code: it only discards work. Verdicts are
/// unchanged; a reset makes the next lookup of each cache a miss.
#[doc(hidden)]
pub fn reset_process_caches_for_bench() {
    simplified_schema::reset_process_caches();
    DERIVATIONS.lock().expect("phase schema memo poisoned").clear();
    LAYER_PROJECTIONS.lock().expect("layer projection memo poisoned").clear();
    MERGES.lock().expect("trigger merge memo poisoned").clear();
    slots::cache::clear();
}

/// One template an effective schema would resolve
/// ([`DarkmatterSchemas::pending_templates_for`]).
#[derive(Debug, Clone)]
pub struct PendingTemplate {
    /// The template as its layer resolves it: a trigger payload without the
    /// top-level properties a higher layer redeclares
    /// ([`PendingSchema::without_properties`](simplified_schema::slots::PendingSchema::without_properties)).
    pub pending: simplified_schema::slots::PendingSchema,
    /// The slots the effective schema depends on: `pending`'s slots.
    pub slots: Vec<simplified_schema::simplified::Slot>,
}

/// The top-level properties a resolved layer declares in every one of its
/// alternatives (each arm of a root union), so that no lower layer's
/// declaration of them survives the whole-property merge.
fn declared_by_json(json_schema: &Value) -> Vec<String> {
    let names = |schema: &Value| -> Vec<String> {
        schema.get("properties").and_then(Value::as_object).map(|properties| properties.keys().cloned().collect()).unwrap_or_default()
    };
    match json_schema.get("anyOf").and_then(Value::as_array) {
        Some(arms) => {
            let mut arms = arms.iter().map(names);
            let first = arms.next().unwrap_or_default();
            arms.fold(first, |kept, arm| kept.into_iter().filter(|name| arm.contains(name)).collect())
        }
        None => names(json_schema),
    }
}

/// [`declared_by_json`] for a template that has not resolved, read without
/// evaluating it: the same names its resolution will declare, a root union's
/// being those every arm declares
/// ([`PendingSchema::declared_properties`](simplified_schema::slots::PendingSchema::declared_properties)).
fn declared_by_template(pending: &simplified_schema::slots::PendingSchema) -> Vec<String> {
    pending.declared_properties()
}

/// The top-level properties a matched trigger payload declares.
fn declared_by_payload(payload: &library_triggers::assemble::ResolvedPayload) -> Vec<String> {
    match &payload.pending {
        Some(pending) => declared_by_template(pending),
        None => declared_by_json(&payload.json_schema),
    }
}

/// The one selection of which trigger slots resolve, shared by pre-flight
/// ([`DarkmatterSchemas::pending_templates_for`]) and runtime
/// ([`DarkmatterSchemas::effective_for`]): for each matched trigger layer,
/// lowest first, the top-level properties the document layer or a later
/// (higher) trigger layer redeclares. Whole-property replacement discards
/// that layer's declaration of them, so their slots are never read or
/// prompted for. The baseline is the lowest layer and holds no slots.
fn discarded_by_higher_layers(document: &[String], triggers: &[Vec<String>]) -> Vec<Vec<String>> {
    (0..triggers.len())
        .map(|index| {
            let mut discarded: Vec<String> =
                document.iter().chain(triggers[index + 1..].iter().flatten()).cloned().collect();
            discarded.sort();
            discarded.dedup();
            discarded
        })
        .collect()
}

/// What identifies a document's `$schema` template beyond the schema files
/// it read: the value as written (an inline template's whole text is here)
/// and the folder it resolves from.
fn document_template_identity(value: &Value, base_dir: &Path) -> String {
    format!(
        "document\0{}\0{}",
        biscuit_file::to_forward_slash_string(base_dir),
        biscuit_hash::canonical_json(value)
    )
}

#[derive(Clone)]
struct BaselineSchema {
    /// Held as `Arc<Value>` so `effective_for` shares it by reference (a
    /// refcount bump) instead of deep-cloning the whole baseline schema on the
    /// common baseline-only / baseline+document paths (F29).
    json_schema: Arc<Value>,
    /// The canonical digest of `json_schema`, when known without serializing
    /// it (the shipped baseline's, generated with its artifact). `None` for
    /// a caller's baseline, whose digest the validator cache computes once
    /// per allocation.
    digest: Option<SchemaDigest>,
    advisories: Vec<SchemaAdvisory>,
    declarations: BaselineDeclarations,
    /// The top-level keys `json_schema` marks isolated ([`isolated`]).
    isolated_keys: Arc<BTreeSet<String>>,
}

/// What a baseline declares, for reading it the way the document and trigger
/// layers are read rather than through its compiled JSON Schema alone.
#[derive(Clone)]
enum BaselineDeclarations {
    /// Darkmatter's own baseline, whose shape is compiled in and definition-free.
    Darkmatter,
    /// A caller's baseline. A raw JSON Schema one holds its conservative
    /// projection ([`RawDeclarations`](crate::markdown::compose::expression::RawDeclarations))
    /// as `shape`, for inspection only.
    Custom {
        shape: Arc<SchemaShape>,
        definitions: Arc<DefinitionTable>,
        /// The SimplifiedSchema root a phase lowers; `None` for a raw JSON
        /// Schema baseline, whose authored constraints hold in every phase.
        simplified: Option<Arc<SchemaRoot>>,
    },
}

impl BaselineDeclarations {
    fn custom(simplified: Option<&SchemaRoot>, definitions: Arc<DefinitionTable>, json_schema: &Value) -> Self {
        let shape = match simplified {
            Some(SchemaRoot::Single(shape)) => shape.clone(),
            _ => declarations_of_json_schema(json_schema),
        };
        Self::Custom { shape: Arc::new(shape), definitions, simplified: simplified.cloned().map(Arc::new) }
    }

    /// What a phase projection of this baseline lowers.
    fn phase_source(&self) -> PhaseSource {
        match self {
            Self::Darkmatter => PhaseSource::Darkmatter,
            Self::Custom { simplified: Some(root), definitions, .. } => {
                PhaseSource::Root(Arc::clone(root), Arc::clone(definitions))
            }
            Self::Custom { simplified: None, .. } => PhaseSource::Raw,
        }
    }

    fn shape(&self) -> SchemaShape {
        match self {
            Self::Darkmatter => match darkmatter_base_schema_ref() {
                SchemaRoot::Single(shape) => shape.clone(),
                SchemaRoot::Union(_) => SchemaShape::default(),
            },
            Self::Custom { shape, .. } => shape.as_ref().clone(),
        }
    }

    fn definitions(&self) -> Option<&Arc<DefinitionTable>> {
        match self {
            Self::Darkmatter => None,
            Self::Custom { definitions, .. } => Some(definitions),
        }
    }
}

/// The declarations a layer with no SimplifiedSchema projection can prove.
fn declarations_of_json_schema(json_schema: &Value) -> SchemaShape {
    crate::markdown::compose::expression::RawDeclarations::from_json_schema(json_schema).to_schema_shape()
}

/// The SimplifiedSchema declarations a layer's phase projection lowers.
#[derive(Clone)]
enum PhaseSource {
    /// A raw JSON Schema layer: its authored constraints hold in every phase.
    Raw,
    /// Darkmatter's shipped baseline ([`darkmatter_shared_baseline`]).
    Darkmatter,
    Root(Arc<SchemaRoot>, Arc<DefinitionTable>),
    /// An object payload's shape.
    Shape(Arc<SchemaShape>, Arc<DefinitionTable>),
    /// A registered root union's inline arms.
    Arms(Arc<[SchemaShape]>, Arc<DefinitionTable>),
}

impl PhaseSource {
    /// A trigger layer's declarations: its root union's arms, its object
    /// shape, or nothing for a raw payload.
    fn of_trigger(layer: &TriggerLayer) -> Self {
        match (&layer.union_arms, &layer.shape) {
            (Some(arms), _) => Self::Arms(Arc::clone(arms), Arc::clone(&layer.definitions)),
            (None, Some(shape)) => Self::Shape(Arc::clone(shape), Arc::clone(&layer.definitions)),
            (None, None) => Self::Raw,
        }
    }

    /// The layer lowered with `phase`'s presence rules; `None` for a raw layer.
    fn lower(&self, phase: SchemaPhase) -> Result<Option<Value>, SchemaError> {
        let lowered = match self {
            Self::Raw => return Ok(None),
            Self::Darkmatter => {
                let (root, definitions) = darkmatter_shared_baseline();
                phase::lower(root, definitions, phase)
            }
            Self::Root(root, definitions) => phase::lower(root, definitions, phase),
            Self::Shape(shape, definitions) => phase::lower(&SchemaRoot::Single(shape.as_ref().clone()), definitions, phase),
            Self::Arms(arms, definitions) => {
                let root = SchemaRoot::Union(arms.iter().cloned().map(simplified_schema::SchemaArm::Inline).collect());
                phase::lower(&root, definitions, phase)
            }
        };
        lowered.map(Some)
    }
}

/// One baseline or trigger layer as merged into an effective schema: its
/// resolved JSON Schema (already pruned of the declarations a higher layer
/// won), the identity it is merged under, and what its phase projection
/// lowers.
#[derive(Clone)]
struct PhaseLayer {
    json: Arc<Value>,
    digest: SchemaDigest,
    source: PhaseSource,
}

/// The layers an [`EffectiveSchema`] was merged from, which its phase
/// projection lowers and merges again. The document layer's declarations
/// are [`EffectiveSchema::simplified`] and its definitions.
#[derive(Clone, Default)]
struct PhaseLayers {
    baseline: Option<PhaseLayer>,
    triggers: Vec<PhaseLayer>,
    document: Option<Arc<Value>>,
    /// The file each alternative of the document's own `$schema` sequence
    /// references, by index (`None` for an inline mapping); empty when
    /// `$schema` is not a sequence. Locates a declaration a report names.
    document_arm_files: Arc<[Option<PathBuf>]>,
}

/// A resolved trigger payload layer, ready to merge into the effective schema.
#[derive(Clone)]
struct TriggerLayer {
    /// The trigger envelope (for origin attribution; a file is also a
    /// dependency).
    source: library_triggers::TriggerSource,
    /// The resolved payload JSON Schema (guaranteed simple-object), shared
    /// with the registry that resolved it.
    json_schema: Arc<Value>,
    /// The canonical digest of `json_schema`.
    digest: SchemaDigest,
    /// The payload's SimplifiedSchema object shape, when it has one; for a
    /// root union, the editor view of every arm
    /// ([`simplified_schema::root_union_property_shape`]).
    shape: Option<Arc<SchemaShape>>,
    /// A registered root union's inline arms, which the editor narrows to
    /// the authored frontmatter; `None` for an object payload.
    union_arms: Option<Arc<[SchemaShape]>>,
    /// The cyclic named types `shape` reaches.
    definitions: Arc<DefinitionTable>,
    /// Payload dependency edges (referenced files + imports + examples).
    dependencies: Vec<PathBuf>,
    advisories: Vec<SchemaAdvisory>,
    /// The files declaring the payload's imported defaults.
    default_files: simplified_schema::resolve::DefaultFiles,
    contested_defaults: simplified_schema::resolve::ContestedDefaults,
    /// The registered host that supplied this trigger; `None` for a schema
    /// root or bundle trigger.
    registered: Option<Arc<crate::config::registration::RegisteredHostProfile>>,
    /// The top-level keys the payload marks isolated, read before a higher
    /// layer pruned any declaration from `json_schema`.
    isolated_keys: BTreeSet<String>,
    /// Whether an additive registered trigger supplied it
    /// ([`SchemaLayers::additive`]).
    additive: bool,
    /// An additive template this pass could not resolve, layered with no
    /// suggestions ([`SchemaLayers::withheld`]).
    withheld: bool,
}

/// The sticky union of the isolated keys of `baseline`, `triggers`, and
/// `document`. The baseline-only schema shares the baseline's set.
fn layered_isolated_keys(
    baseline: Option<&BaselineSchema>,
    triggers: &[TriggerLayer],
    document: Option<&simplified_schema::resolve::ResolvedSchema>,
) -> Arc<BTreeSet<String>> {
    let document_keys = document.map(|document| isolated_keys_in_json(&document.json_schema)).unwrap_or_default();
    if triggers.iter().all(|layer| layer.isolated_keys.is_empty()) && document_keys.is_empty() {
        return baseline.map(|base| Arc::clone(&base.isolated_keys)).unwrap_or_default();
    }
    let mut keys = baseline.map(|base| base.isolated_keys.as_ref().clone()).unwrap_or_default();
    for layer in triggers {
        keys.extend(layer.isolated_keys.iter().cloned());
    }
    keys.extend(document_keys);
    Arc::new(keys)
}

/// The registered host that identifies a document with its matched trigger
/// indices, and the matching additive registered triggers
/// ([`DarkmatterSchemas::registered_parts`]).
type RegisteredParts = (
    Option<(Arc<crate::config::registration::RegisteredHostProfile>, Vec<usize>)>,
    Vec<crate::config::registration::AdditiveMember>,
);

/// Whether a template failed to resolve only because this pass could not
/// evaluate it: no session or one that never evaluates
/// ([`SchemaError::UnresolvedSlots`]), or a read nobody granted.
fn suggestions_unavailable(error: &SchemaError) -> bool {
    match error {
        SchemaError::UnresolvedSlots(_) => true,
        SchemaError::SlotResolution(failure) => slots::session::needs_grant(&failure.error),
        _ => false,
    }
}

/// What each additive layer, lowest first, leaves to the layers above it:
/// the top-level properties the document, the selected host's matched
/// payloads, a matched root trigger, or a later additive layer declares.
fn additive_discards(
    additive: &[crate::config::registration::AdditiveMember],
    higher: &[String],
) -> Vec<Vec<String>> {
    let declared: Vec<Vec<String>> = additive.iter().map(|member| declared_by_payload(&member.trigger().payload)).collect();
    discarded_by_higher_layers(higher, &declared)
}

/// A matched root or bundle trigger awaiting layering, with its payload.
type MatchedTrigger<'a> = (
    &'a library_triggers::LoadedTrigger,
    std::borrow::Cow<'a, library_triggers::assemble::ResolvedPayload>,
);

/// The registered origin of `layers`' registered triggers, when any layered.
fn registered_layers(layers: &[TriggerLayer]) -> Option<RegisteredLayers> {
    let mut registered: Option<RegisteredLayers> = None;
    for layer in layers {
        let Some(host) = &layer.registered else { continue };
        let Some(trigger) = host.triggers().iter().find(|trigger| trigger.trigger.source == layer.source) else { continue };
        registered.get_or_insert_with(|| RegisteredLayers::of(host)).triggers.push(trigger.location.clone());
    }
    registered
}

/// The registered `profile`'s triggers at `matched` (the selection's matched
/// indices, bundle-path order) that carry a payload: what layers into the
/// document's schema. A matcher-only trigger identifies the host and
/// contributes nothing.
fn registered_matches<'p>(
    profile: &'p crate::config::registration::RegisteredHostProfile,
    matched: &[usize],
) -> Vec<&'p crate::config::registration::RegisteredTrigger> {
    matched
        .iter()
        .filter_map(|index| profile.triggers().get(*index))
        .filter(|registered| registered.trigger.envelope.payload.is_some())
        .inspect(|registered| {
            timings::matched_trigger(|| registered.trigger.source.file_name().map_or_else(|| registered.trigger.source.to_string(), str::to_owned));
        })
        .collect()
}

/// [`registered_matches`] with each trigger's index in the profile.
fn registered_matches_indexed<'p>(
    profile: &'p crate::config::registration::RegisteredHostProfile,
    matched: &[usize],
) -> Vec<(usize, &'p crate::config::registration::RegisteredTrigger)> {
    matched
        .iter()
        .filter_map(|&index| Some((index, profile.triggers().get(index)?)))
        .filter(|(_, registered)| registered.trigger.envelope.payload.is_some())
        .collect()
}

/// Whether the root trigger `root` (with its pre-resolved payload, when the
/// registry has one) is the registered trigger `registered` seen again
/// through a schema root or an embedded bundle: the same envelope and
/// payload from the same source. A file is the same when its disk identity
/// is; an embedded document when its bundle, name, and payload digest are.
/// A same-named unrelated file, or a disk copy of an embedded member, is a
/// distinct trigger.
fn same_registered_trigger(
    registered: &crate::config::registration::RegisteredTrigger,
    root: &library_triggers::LoadedTrigger,
    root_payload: Option<&library_triggers::assemble::ResolvedPayload>,
) -> bool {
    if root.envelope != registered.trigger.envelope {
        return false;
    }
    match (&root.source, &registered.trigger.source) {
        (TriggerSource::File(root_path), TriggerSource::File(registered_path)) => {
            if root_path.file_name() != registered_path.file_name() {
                return false;
            }
            if root_payload.is_some_and(|payload| *payload.json_schema != *registered.payload.json_schema) {
                return false;
            }
            let identity = |path: &Path| {
                biscuit_file::PathIdentity::new(&biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf()))
            };
            identity(root_path) == identity(registered_path)
        }
        (embedded @ TriggerSource::Embedded { .. }, registered_source @ TriggerSource::Embedded { .. }) => {
            let digest = |payload: &library_triggers::assemble::ResolvedPayload| {
                payload.digest.unwrap_or_else(|| simplified_schema::validate::SchemaDigest::canonical(&payload.json_schema))
            };
            embedded == registered_source && root_payload.is_some_and(|payload| digest(payload) == digest(&registered.payload))
        }
        _ => false,
    }
}

/// The cache identity of a registered trigger layer: its payload's digest
/// with the registering manifest's identity and content revision, and the
/// trigger's registration mode, folded in, so a changed host revision (or an
/// additive layer of an equal payload) never reuses a validator built for
/// another, even when the payload itself is equal.
fn registered_digest(
    payload: SchemaDigest,
    host: &crate::config::registration::RegisteredHostProfile,
    mode: library_triggers::RegistrationMode,
) -> SchemaDigest {
    let provenance = format!(
        "registered-host\0{}\0{}\0{}\0{}",
        biscuit_file::to_forward_slash_string(&host.manifest().path),
        host.manifest().content_hash,
        host.revision(),
        mode.token()
    );
    let provenance = SchemaDigest {
        identity: simplified_schema::validate::SchemaIdentity::canonical(biscuit_hash::xx_hash_bytes(provenance.as_bytes())),
        judges_files: false,
    };
    LayeredIdentity::derived_from(payload).layer(LayerRole::Trigger, provenance).finish()
}

impl DarkmatterSchemas {
    /// Creates a new [`DarkmatterSchemas`] with no baseline, resolving file
    /// values through the request's `context`.
    pub fn new(context: biscuit_file::FileResolutionContext) -> Self {
        Self {
            baseline: None,
            cache: document_validator_cache(),
            triggers: None,
            schema_roots: None,
            embedded_bundles: Vec::new(),
            file_resolution_context: context,
            kind_registry: None,
            slot_session: None,
            slot_pins_only: false,
            registered_hosts: None,
        }
    }

    /// Layers the triggers of the registered host that identifies a document
    /// ([`RegisteredHosts::identify`](crate::config::registration::RegisteredHosts::identify))
    /// over the baseline and under the schema roots' triggers. A document no
    /// host identifies, or several do, gets no registered layer.
    ///
    /// A caller running a host itself (with its own embedded bundle and host
    /// globals) does not attach registrations: registration supplies analysis
    /// types and never replaces a caller's host.
    #[must_use]
    pub fn with_registered_hosts(mut self, hosts: Arc<crate::config::registration::RegisteredHosts>) -> Self {
        self.registered_hosts = Some(hosts);
        self
    }

    /// The attached registered hosts.
    #[must_use]
    pub fn registered_hosts(&self) -> Option<&Arc<crate::config::registration::RegisteredHosts>> {
        self.registered_hosts.as_ref()
    }

    /// The host `source` is analyzed as, judged in this instance's context
    /// (the document's own): [`select`](crate::config::registration::select)
    /// over the attached registered hosts. Passive.
    #[must_use]
    pub fn host_selection_for(&self, source: &Markdown) -> crate::config::registration::Selected {
        crate::config::registration::select(
            self.registered_hosts.as_deref(),
            &frontmatter_as_json(source),
            document_path(source),
            &self.file_resolution_context,
        )
    }

    /// The condition-by-condition trace of the registered host that
    /// identifies `source`, for inspection (`md schema triggers`): its
    /// origin, with [`RegisteredLayers::triggers`] naming the triggers that
    /// layer, and every trigger in bundle-path order. `None` when no single
    /// registered host identifies the document.
    ///
    /// The matched concrete payloads go through the same checked merge
    /// ([`checked_layer`](crate::config::registration::RegisteredHostProfile::checked_layer))
    /// validation and composition run, so a match whose payloads cannot be
    /// layered carries [`RegisteredTrace::conflict`]. A template payload is
    /// left out of that check: it stays pending in this passive trace and is
    /// checked once a resolving consumer makes it concrete.
    #[must_use]
    pub fn registered_trace(&self, source: &Markdown) -> Option<RegisteredTrace> {
        let (profile, matched) = self.registered_identification(source)?;
        let frontmatter = frontmatter_as_json(source);
        let document = document_path(source);
        let context = &self.file_resolution_context;
        let mut origin = RegisteredLayers::of(&profile);
        origin.triggers = registered_matches(&profile, &matched)
            .into_iter()
            .map(|trigger| trigger.location.clone())
            .collect();
        let concrete: Vec<usize> = registered_matches_indexed(&profile, &matched)
            .into_iter()
            .filter(|(_, registered)| registered.payload.pending.is_none())
            .map(|(index, _)| index)
            .collect();
        let conflict = profile.checked_layer(&concrete).err().and_then(|conflict| {
            match conflict.into_error(&profile, document) {
                SchemaError::HostTriggerConflict(conflict) => Some(*conflict),
                _ => None,
            }
        });
        let triggers = profile
            .triggers()
            .iter()
            .map(|registered| {
                let subject = match document {
                    Some(document) => library_triggers::PathSubject::new(document, context).with_pattern_cwd(context.base_dir()),
                    None => library_triggers::PathSubject::detached(),
                };
                let conditions: Vec<library_triggers::TriggerConditionTrace> = registered
                    .trigger
                    .envelope
                    .conditions
                    .0
                    .iter()
                    .enumerate()
                    .map(|(index, condition)| {
                        let matched = library_triggers::matches(condition, &frontmatter, &subject);
                        library_triggers::TriggerConditionTrace {
                            index,
                            matched,
                            defeat: (!matched).then(|| library_triggers::first_defeat(condition, &frontmatter, &subject)).flatten(),
                        }
                    })
                    .collect();
                library_triggers::TriggerTraceEntry {
                    source: registered.trigger.source.clone(),
                    name: registered.trigger.envelope.name.clone(),
                    matched: conditions.iter().all(|condition| condition.matched),
                    pending: registered.payload.pending.is_some(),
                    registration_mode: registered.trigger.envelope.registration_mode,
                    conditions,
                }
            })
            .collect();
        Some(RegisteredTrace { origin, triggers, conflict })
    }

    /// Which registered host identifies `source`
    /// ([`RegisteredHosts::identify`](crate::config::registration::RegisteredHosts::identify)
    /// in this instance's context), with its matched triggers and warnings.
    /// Reads nothing. [`HostSelection::Md`](crate::config::registration::HostSelection::Md)
    /// without registered hosts.
    #[must_use]
    pub fn registered_selection_for(&self, source: &Markdown) -> crate::config::registration::Selected {
        match &self.registered_hosts {
            Some(hosts) => hosts.identify(&frontmatter_as_json(source), document_path(source), &self.file_resolution_context),
            None => crate::config::registration::Selected::md(),
        }
    }

    /// The registered host whose triggers layer into `source`'s schema, with
    /// the indices of its matched triggers; `None` without registrations or a
    /// single identifying host.
    fn registered_identification(
        &self,
        source: &Markdown,
    ) -> Option<(Arc<crate::config::registration::RegisteredHostProfile>, Vec<usize>)> {
        self.registered_parts(source).0
    }

    /// [`Self::registered_identification`] with the matching additive
    /// registered triggers that carry a payload
    /// ([`Selected::additive`](crate::config::registration::Selected::additive)),
    /// which apply whichever host identifies the document, none included.
    pub(super) fn registered_parts(&self, source: &Markdown) -> RegisteredParts {
        if self.registered_hosts.is_none() {
            return (None, Vec::new());
        }
        let selected = self.registered_selection_for(source);
        let additive: Vec<_> =
            selected.additive.into_iter().filter(|member| member.trigger().trigger.envelope.payload.is_some()).collect();
        match selected.selection {
            crate::config::registration::HostSelection::Registered(profile) => (Some((profile, selected.matched)), additive),
            _ => (None, additive),
        }
    }

    /// Resolves a template layer (a `$schema` or matched trigger payload
    /// holding `{{ … }}` slots) through `session` before it is layered.
    /// Without a session such a layer makes [`Self::effective_for`] fail with
    /// [`SchemaError::UnresolvedSlots`].
    #[must_use]
    pub fn with_slot_session(mut self, session: Arc<slots::SlotSession>) -> Self {
        self.slot_session = Some(session);
        self
    }

    /// The collect-and-approve step for `source`: the session's batched
    /// prompt ([`slots::SlotSession::approve_reads`]) about the reads the
    /// slots of `source`'s templates ([`Self::pending_templates_for`]) name.
    /// Returns how many reads were asked about; `0` without a session.
    /// Passive: nothing is resolved, and nothing a slot names is read.
    ///
    /// ## Errors
    ///
    /// The approval handler's own failure.
    pub fn approve_slot_reads(&self, source: &Markdown) -> Result<usize, crate::markdown::compose::ShellExpansionError> {
        let Some(session) = &self.slot_session else {
            return Ok(0);
        };
        session.approve_reads(&self.pending_templates_for(source), &self.file_resolution_context)
    }

    /// Uses only the snapshots the session already pinned: a template no
    /// earlier pass resolved stays [`SchemaError::UnresolvedSlots`], so this
    /// pass reads nothing a slot names. An editor resolves on a worker and
    /// serves its requests this way from the worker's session.
    #[must_use]
    pub fn with_slot_pins_only(mut self, pins_only: bool) -> Self {
        self.slot_pins_only = pins_only;
        self
    }

    /// `pending`, a template met while preparing a layer, resolved through
    /// the session; `unresolved` (the error that met it) without one.
    fn resolve_template(
        &self,
        unresolved: SchemaError,
        template: &str,
    ) -> Result<simplified_schema::resolve::ResolvedSchema, SchemaError> {
        let (Some(session), SchemaError::UnresolvedSlots(slots)) = (&self.slot_session, &unresolved) else {
            return Err(unresolved);
        };
        let Some(pending) = slots.pending.as_ref() else {
            return Err(unresolved);
        };
        preparation_memo::note_template_resolved();
        session
            .resolve(pending, template, &self.file_resolution_context, self.slot_pins_only)
            .map(|resolved| simplified_schema::resolve::ResolvedSchema::clone(&resolved))
    }

    /// Records the launch-area anchor (typically the captured launch area).
    ///
    /// Per D2 the launch area is **not** a resolution input for a
    /// document-authored `format: darkmatter-file` value: those resolve
    /// document-first then against the repository root, never the launch
    /// area or the ambient CWD. This anchor is retained for structural parity
    /// with the validator-cache identity (it still participates in
    /// `ComposeOptions`/cache identity) but does not change the resolved path.
    #[must_use]
    pub fn with_file_ref_fallback_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cache = self.cache.with_file_ref_fallback_dir(dir);
        self
    }

    /// Records the contexts caller-supplied properties were authored in, so
    /// their `match()` globs are judged from there rather than from the
    /// document's folder.
    #[must_use]
    pub(crate) fn with_caller_origins(mut self, origins: validate::CallerOrigins) -> Self {
        self.cache = self.cache.with_caller_origins(origins);
        self
    }

    pub(crate) fn caller_origins(&self) -> &validate::CallerOrigins {
        self.cache.caller_origins()
    }

    /// Marks the top-level properties in `records` as caller-supplied: a
    /// bare or `./` `match()` pattern on one of them is judged from the
    /// record's origin (typically the launch directory) rather than from the
    /// document's folder, as composition judges it.
    #[must_use]
    pub fn with_caller_input_records(self, records: &crate::markdown::compose::CallerInputRecords) -> Self {
        self.with_caller_origins(validate::CallerOrigins::new(
            records
                .iter()
                .map(|(property, record)| (property.clone(), record.origin().clone())),
        ))
    }

    /// This instance resolving through `context` instead, keeping its
    /// baseline and trigger registry: one configuration validating documents
    /// that each carry their own context.
    #[must_use]
    pub fn with_file_resolution_context(
        mut self,
        context: biscuit_file::FileResolutionContext,
    ) -> Self {
        self.file_resolution_context = context;
        self
    }

    /// Whether this instance's baseline is Darkmatter's own compiled one.
    #[must_use]
    pub fn uses_darkmatter_baseline(&self) -> bool {
        matches!(self.baseline, Some(BaselineSchema { declarations: BaselineDeclarations::Darkmatter, .. }))
    }

    /// The context this instance resolves through.
    #[must_use]
    pub fn file_resolution_context(&self) -> &biscuit_file::FileResolutionContext {
        &self.file_resolution_context
    }

    /// Attaches a parsed SimplifiedSchema as the baseline.
    ///
    /// ## Errors
    ///
    /// Returns [`SchemaError::Convert`] if the schema cannot be converted to
    /// JSON Schema, or [`SchemaError::Baseline`] if the resulting JSON Schema
    /// is not a simple object schema (rooted at `"type": "object"` with only
    /// `properties` / `required`).
    pub fn with_baseline(self, schema: SchemaRoot) -> Result<Self, SchemaError> {
        self.with_baseline_and_definitions(&schema, &DefinitionTable::default())
    }

    /// [`Self::with_baseline`] for a schema whose stored named types are
    /// references into `definitions`.
    pub(crate) fn with_baseline_and_definitions(
        mut self,
        schema: &SchemaRoot,
        definitions: &DefinitionTable,
    ) -> Result<Self, SchemaError> {
        let json = to_json_schema_with_definitions(schema, definitions).map_err(|err| match err {
            SchemaError::UnresolvedSlots(_) => slots::codes::refuse_slots_in_baseline("the baseline", err),
            err => SchemaError::Baseline {
                message: "baseline could not be converted to JSON Schema".into(),
                source: Some(Box::new(err)),
            },
        })?;
        let declarations = BaselineDeclarations::custom(Some(schema), Arc::new(definitions.clone()), &json);
        self.set_baseline_json(json, Vec::new(), declarations)?;
        Ok(self)
    }

    /// Loads a baseline schema from a YAML or JSON file. Uses the same
    /// disambiguation rule as document `$schema` references, except that a
    /// global catalog ([`catalog::is_global_catalog`]) contributes its resolved
    /// `fm` definition, as Darkmatter's built-in baseline does.
    ///
    /// ## Errors
    ///
    /// Propagates [`SchemaError::Io`], the referenced-file format errors
    /// ([`SchemaError::NotASchemaDocument`], [`SchemaError::UnsupportedJsonDialect`],
    /// [`SchemaError::InvalidJsonSchema`]), or [`SchemaError::Baseline`]
    /// depending on the failure shape; a catalog
    /// that does not load is a [`SchemaError::Baseline`] whose message is the
    /// field-located [`catalog::CatalogError`].
    ///
    /// ## Notes
    ///
    /// One call reads each schema file once: the bytes read to recognize a
    /// catalog are the ones resolved, and a file several catalog globals
    /// import is read for the first of them only.
    pub fn with_baseline_from_file(self, path: impl AsRef<Path>) -> Result<Self, SchemaError> {
        simplified_schema::resolve::buffers::with_reads_retained(|| self.load_baseline_file(path.as_ref()))
    }

    fn load_baseline_file(mut self, path: &Path) -> Result<Self, SchemaError> {
        let base = path.parent().unwrap_or_else(|| Path::new("."));
        // Read through the retaining scope, so resolving the file below reuses these bytes.
        let text = simplified_schema::resolve::buffers::read_to_string(path).ok();
        if let Some(text) = text.as_deref().filter(|text| catalog::is_global_catalog(text)) {
            let loaded = catalog::GlobalCatalog::from_text(
                path,
                text,
                catalog::DARKMATTER_GLOBALS,
                &self.file_resolution_context,
            )
            .map_err(|error| match error.reason {
                catalog::CatalogErrorReason::SlotsNotAllowed(ref unresolved) => SchemaError::Baseline {
                    message: error.to_string(),
                    source: Some(Box::new(SchemaError::UnresolvedSlots(unresolved.clone()))),
                },
                _ => SchemaError::Baseline { message: error.to_string(), source: None },
            })?;
            let (schema, definitions) = loaded.baseline().expect("Darkmatter's requirements include `fm`");
            let json = to_json_schema_with_definitions(&schema, &definitions)
                .map_err(|error| slots::codes::refuse_slots_in_baseline("the baseline", error))?;
            let declarations = BaselineDeclarations::custom(Some(&schema), definitions, &json);
            self.set_baseline_json(json, Vec::new(), declarations)?;
            return Ok(self);
        }
        // Drive resolution through the file-reference path so YAML/JSON
        // disambiguation matches `$schema` references.
        let yaml_value = serde_yaml_ng::Value::String(path.to_string_lossy().into_owned());
        let resolved = resolve::resolve_yaml_schema(&yaml_value, base, &self.file_resolution_context)
            .map_err(|err| match err {
                SchemaError::Io { .. } => err,
                SchemaError::NotASchemaDocument { .. }
                | SchemaError::UnsupportedJsonDialect { .. }
                | SchemaError::InvalidJsonSchema { .. } => err,
                SchemaError::UnresolvedSlots(_) => slots::codes::refuse_slots_in_baseline("the baseline", err),
                other => SchemaError::Baseline {
                    message: format!("could not load baseline from `{}`", path.display()),
                    source: Some(Box::new(other)),
                },
            })?;
        let declarations =
            BaselineDeclarations::custom(resolved.simplified.as_ref(), resolved.definitions, &resolved.json_schema);
        self.set_baseline_json(resolved.json_schema, resolved.advisories, declarations)?;
        Ok(self)
    }

    /// Attaches a raw JSON Schema as the baseline.
    ///
    /// ## Errors
    ///
    /// Returns [`SchemaError::Baseline`] when the value is not a simple
    /// object schema.
    pub fn with_baseline_json_schema(mut self, value: Value) -> Result<Self, SchemaError> {
        let declarations = BaselineDeclarations::custom(None, Arc::default(), &value);
        self.set_baseline_json(value, Vec::new(), declarations)?;
        Ok(self)
    }

    /// Attaches Darkmatter's built-in frontmatter schema as the baseline.
    ///
    /// ## Errors
    ///
    /// Returns [`SchemaError::Baseline`] if the built-in schema is not a
    /// simple object schema. This indicates a library defect.
    pub fn with_darkmatter_baseline_json_schema(self) -> Result<Self, SchemaError> {
        self.with_darkmatter_baseline_in(shipped::registry())
    }

    /// [`Self::with_darkmatter_baseline_json_schema`] with the baseline of
    /// `registry`, for tests that inject a refused artifact. The baseline
    /// check runs unless the baseline came from an accepted artifact, whose
    /// generation ran it.
    ///
    /// ## Errors
    ///
    /// As [`Self::with_darkmatter_baseline_json_schema`].
    #[doc(hidden)]
    pub fn with_darkmatter_baseline_in(mut self, registry: &shipped::Registry) -> Result<Self, SchemaError> {
        let baseline = registry.baseline();
        let json_schema = Arc::clone(&baseline.json_schema);
        if !registry.baseline_is_accepted() {
            crate::note_work!(BaselineCheck);
            simplified_schema::resolve::validate_baseline_schema(&json_schema)?;
        }
        let isolated_keys = if std::ptr::eq(registry, shipped::registry()) {
            Arc::clone(darkmatter_baseline_isolated_keys())
        } else {
            Arc::new(isolated_keys_in_json(&json_schema))
        };
        self.baseline = Some(BaselineSchema {
            json_schema,
            digest: Some(baseline.digest),
            advisories: Vec::new(),
            declarations: BaselineDeclarations::Darkmatter,
            isolated_keys,
        });
        Ok(self)
    }

    fn set_baseline_json(
        &mut self,
        value: Value,
        advisories: Vec<SchemaAdvisory>,
        declarations: BaselineDeclarations,
    ) -> Result<(), SchemaError> {
        crate::note_work!(BaselineCheck);
        simplified_schema::resolve::validate_baseline_schema(&value)?;
        self.baseline = Some(BaselineSchema {
            isolated_keys: Arc::new(isolated_keys_in_json(&value)),
            json_schema: Arc::new(value),
            digest: None,
            advisories,
            declarations,
        });
        Ok(())
    }

    /// Enables schema-trigger discovery in the five [schema roots](roots) of
    /// this instance's context, which must be the checked document's own
    /// context.
    ///
    /// The scan is performed eagerly at configuration time and recovers per
    /// trigger: an invalid trigger is skipped and reported by
    /// [`Self::discovery_findings`] while every valid one is installed. The
    /// resulting [`library_triggers::TriggerRegistry`] is stored and consumed by
    /// [`Self::effective_for`], whose bare-name `$schema` lookup also
    /// searches its roots ([`Self::with_schema_root_lookup`] gives that lookup
    /// alone).
    ///
    /// [`DarkmatterSchemas::new`] never scans disk — discovery is opt-in via
    /// this method or [`Self::with_trigger_registry`].
    ///
    /// ## Errors
    ///
    /// Only discovery's infrastructure failures (see [`triggers::scan`]): an
    /// unreadable schema root or enumerated file, a case-fold collision, or
    /// an invalid embedded bundle structure.
    pub fn with_trigger_discovery(self) -> Result<Self, SchemaError> {
        let registry =
            triggers::scan_with_embedded(&self.file_resolution_context, &self.embedded_bundles)?;
        Ok(self.with_trigger_registry(registry))
    }

    /// Registers a host's embedded trigger bundle as a last-resort trigger
    /// location after the five schema roots.
    ///
    /// A bundle trigger applies only when no schema root holds a file of the
    /// same name; its `$schema` and imports resolve inside the bundle. When a
    /// registry is already installed (by [`Self::with_trigger_discovery`] or
    /// [`Self::with_trigger_registry`]) the bundle is appended to it now;
    /// either way a later [`Self::with_trigger_discovery`] appends it after
    /// its scan. [`Self::with_trigger_registry`] installs its registry as
    /// given, without registered bundles.
    ///
    /// ## Errors
    ///
    /// [`SchemaError::EmbeddedBundle`] (see
    /// [`library_triggers::TriggerRegistry::append_embedded_bundle`]); the instance is
    /// consumed. An invalid trigger in the bundle is a discovery finding, not
    /// an error.
    pub fn with_embedded_trigger_bundle(
        mut self,
        bundle: EmbeddedSchemaBundle,
    ) -> Result<Self, SchemaError> {
        bundle.check()?;
        if let Some(registry) = self.triggers.as_mut() {
            registry.append_embedded_bundle(bundle)?;
        }
        self.embedded_bundles.push(bundle);
        Ok(self)
    }

    /// Attaches a prebuilt trigger registry (e.g. one cached per boundary by
    /// DMLS, or constructed programmatically by a test).
    ///
    /// [`DarkmatterSchemas::new`] never scans disk — discovery is opt-in.
    /// A caller must explicitly ask for discovery (via
    /// [`Self::with_trigger_discovery`]) or supply a prebuilt registry.
    #[must_use]
    pub fn with_trigger_registry(mut self, registry: library_triggers::TriggerRegistry) -> Self {
        self.triggers = Some(registry);
        self
    }

    /// Enables bare-name schema lookup in the five [schema roots](roots) of
    /// this instance's context without discovering triggers: a bare
    /// `$schema` name or `Name@file` import selects from the roots exactly as
    /// it does after [`Self::with_trigger_discovery`], and no trigger is
    /// installed. An installed trigger registry's roots, computed for the same
    /// context, take precedence.
    ///
    /// ## Errors
    ///
    /// [`SchemaError::Io`] when a root's folder cannot be inspected (see
    /// [`SchemaRoots::for_document`](simplified_schema::roots::SchemaRoots::for_document)).
    pub fn with_schema_root_lookup(mut self) -> Result<Self, SchemaError> {
        let roots = simplified_schema::roots::SchemaRoots::for_document(&self.file_resolution_context)?;
        self.schema_roots = Some(roots.search_paths().to_vec());
        Ok(self)
    }

    /// The folders a bare schema name is looked up in, in search order.
    fn bare_name_roots(&self) -> &[PathBuf] {
        match &self.triggers {
            Some(registry) => registry.roots.search_paths(),
            None => self.schema_roots.as_deref().unwrap_or(&[]),
        }
    }

    /// Returns the configured trigger registry, when present.
    pub fn trigger_registry(&self) -> Option<&library_triggers::TriggerRegistry> {
        self.triggers.as_ref()
    }

    /// The schema triggers discovery skipped as invalid, in discovery order;
    /// empty without a registry. They belong to the discovery result, so they
    /// are reported whether or not any effective schema applies.
    #[must_use]
    pub fn discovery_findings(&self) -> &[library_triggers::InvalidTriggerFinding] {
        self.triggers.as_ref().map_or(&[], |registry| registry.findings())
    }

    /// Builds the effective schema for a Markdown document.
    ///
    /// Reads the document's `$schema` frontmatter (if any), resolves it, and
    /// merges the layers in precedence order:
    ///
    /// 1. The caller-configured baseline (if any).
    /// 2. The registered host's checked layer: its matched triggers'
    ///    payloads combined, each property declared once
    ///    ([`config::registration::merge`](crate::config::registration::merge)).
    /// 3. Matching schema-trigger payloads — first schema root first,
    ///    filename-lexicographic within a root, then embedded bundle triggers
    ///    (the registry's built-in order). Shadowing is applied before matching
    ///    (a shadowed file is never in the registry).
    /// 4. The document `$schema` (always wins on conflict).
    ///
    /// When `$schema` is absent, no baseline is configured, and no triggers
    /// match, returns `Ok(None)`.
    ///
    /// ## Errors
    ///
    /// Propagates [`SchemaError`] from parsing, resolution, conversion,
    /// validator construction, trigger-payload resolution, or cycle
    /// detection, and [`SchemaError::HostTriggerConflict`] when the host's
    /// matched triggers cannot be layered as one.
    pub fn effective_for(&self, source: &Markdown) -> Result<Option<EffectiveSchema>, SchemaError> {
        self.effective_for_with_override(source, None)
    }

    /// Builds the effective schema like [`Self::effective_for`], but
    /// `schema_override` — when `Some` — **replaces** the document's own
    /// `$schema` as the document schema layer (an operator override in the
    /// posture of `md schema validate --schema`). The override takes the same
    /// shapes a `$schema` frontmatter value takes: a string file reference or
    /// bare name, an inline mapping, or a root-union sequence, resolved
    /// against the document's own base directory and the configured schema
    /// roots. Baseline and trigger layering, matching, and merge
    /// precedence are unchanged.
    ///
    /// ## Errors
    ///
    /// Propagates [`SchemaError`] from parsing, resolution, conversion,
    /// validator construction, trigger-payload resolution, or cycle detection.
    pub fn effective_for_with_override(
        &self,
        source: &Markdown,
        schema_override: Option<&Value>,
    ) -> Result<Option<EffectiveSchema>, SchemaError> {
        match self.site_schema_with_override(source, schema_override)? {
            SiteSchema::Effective(effective) => Ok(effective),
            SiteSchema::Template { unresolved, .. } => Err(SchemaError::UnresolvedSlots(unresolved)),
        }
    }

    /// The schema an expression site of `source` is typed against: the
    /// effective schema [`Self::effective_for`] builds, or, where that would
    /// fail with [`SchemaError::UnresolvedSlots`], the document layer's
    /// template with the unresolved error kept beside it.
    ///
    /// Slots live only in constraints, so a template declares the same
    /// properties and object members its resolution will. The template holds
    /// the **document** layer only: the pending `$schema` itself, or the
    /// concrete document schema when only a matched trigger payload is
    /// pending. Like [`Self::effective_for`] it never resolves a slot the
    /// session has not already resolved and reads nothing more.
    ///
    /// ## Errors
    ///
    /// Every error [`Self::effective_for`] returns other than
    /// [`SchemaError::UnresolvedSlots`].
    pub fn site_schema_for(&self, source: &Markdown) -> Result<SiteSchema, SchemaError> {
        self.site_schema_with_override(source, None)
    }

    /// The schema [`Self::site_schema_for`] returns, prepared once per key
    /// while one shared observation of local files serves every read
    /// ([`preparation_memo`]); prepared every time otherwise.
    fn site_schema_with_override(
        &self,
        source: &Markdown,
        schema_override: Option<&Value>,
    ) -> Result<SiteSchema, SchemaError> {
        let Some((shared, memo)) = preparation_memo::in_force() else {
            return self.prepare_site_schema(source, schema_override);
        };
        let key = self.preparation_key(source, schema_override);
        if let Some(schema) = memo.get(&shared, &key) {
            crate::note_work!(EffectivePreparationReuse);
            return Ok(SiteSchema::Effective(schema));
        }
        preparation_memo::prepare_and_keep(&memo, key, || self.prepare_site_schema(source, schema_override))
    }

    /// An event-template prefix selected by the authoring trigger.
    /// Matching is passive: it evaluates no expression and reads no declaration target.
    pub fn user_event_template_prefix(&self, source: &Markdown) -> Option<String> {
        let path = document_path(source)?;
        let prefix = crate::user_events::authoring::template_prefix(path)?;
        let registry = self.triggers.as_ref()?;
        let matched = library_triggers::assemble::matched_triggers(registry, &frontmatter_as_json(source), Some(path));
        matched.iter().any(|trigger| crate::user_events::authoring::is_template_trigger(&trigger.source)).then_some(prefix)
    }

    /// Prepare a matched event template without evaluating expressions.
    pub fn prepare_user_event_template(
        &self, source: &Markdown,
    ) -> Result<Option<crate::user_events::template::PreparedTemplate>, crate::user_events::template::TemplateError> {
        let Some(prefix) = self.user_event_template_prefix(source) else { return Ok(None); };
        crate::user_events::template::PreparedTemplate::parse(&prefix, source.loaded_text().unwrap_or(source.content())).map(Some)
    }

    fn prepare_site_schema(
        &self,
        source: &Markdown,
        schema_override: Option<&Value>,
    ) -> Result<SiteSchema, SchemaError> {
        let _resolve = timings::stage(ValidationStage::Resolve);
        crate::note_work!(EffectivePreparation);
        preparation_memo::observe(document_path(source));
        let base_dir = base_dir_for(source, &self.file_resolution_context);
        let frontmatter = source.frontmatter().as_map();
        // An event template declares its facts, not the Markdown envelope.
        let event_template = self.user_event_template_prefix(source).is_some();
        let schema_value = schema_override.or_else(|| (!event_template).then(|| frontmatter.get("$schema")).flatten());

        let schema_roots = self.bare_name_roots();

        // The document's own `$schema` is positioned in its text; an
        // override is no part of the document.
        let authored = schema_value
            .filter(|value| schema_override.is_none() && mentions_slot(value))
            .and_then(|_| authored_document_schema(source));

        // Resolve the document $schema with schema-root context.
        let mut document_arm_files: Arc<[Option<PathBuf>]> = Arc::from([]);
        let resolved = match schema_value {
            Some(value) => {
                // The document must not directly reference a schema-trigger
                // file — triggers activate by placement and match, never by
                // reference. The loader refuses a trigger file as a schema
                // document, so its refusal is reported as that reference.
                // That check reads the bytes the resolution just read.
                let resolution = simplified_schema::resolve::buffers::with_reads_retained(|| {
                    let r = resolve::resolve_authored_schema_with_roots(
                        value,
                        authored.as_ref(),
                        &base_dir,
                        schema_roots,
                        &self.file_resolution_context,
                    )
                    .or_else(|error| self.resolve_template(error, &document_template_identity(value, &base_dir)))
                    .map_err(|error| match library_triggers::assemble::refused_trigger_file(&error) {
                        Some(refused) => library_triggers::assemble::trigger_schema_referenced(&refused.path, refused.site),
                        None => error,
                    })?;
                    library_triggers::assemble::check_document_schema_not_trigger(&r.referenced_files)?;
                    // The selections were just made, so these probe nothing.
                    let arm_files: Vec<Option<PathBuf>> = match value {
                        Value::Array(arms) => arms
                            .iter()
                            .map(|arm| {
                                let reference = arm.as_str()?;
                                simplified_schema::resolve::select_schema_file(reference, &base_dir, schema_roots, &self.file_resolution_context)
                                    .into_result()
                                    .ok()
                            })
                            .collect(),
                        _ => Vec::new(),
                    };
                    Ok::<_, SchemaError>((r, arm_files))
                });
                match resolution {
                    Ok((resolved, arm_files)) => {
                        document_arm_files = arm_files.into();
                        Some(resolved)
                    }
                    Err(SchemaError::UnresolvedSlots(unresolved)) => {
                        let template = unresolved.pending.as_ref().and_then(|pending| pending.template()).map(
                            |(root, definitions)| DocumentTemplate {
                                root: root.clone(),
                                definitions: Arc::clone(definitions),
                            },
                        );
                        return Ok(SiteSchema::Template { template, unresolved });
                    }
                    Err(error) => return Err(error),
                }
            }
            None => None,
        };

        // Trigger matching + payload resolution. A trigger property the
        // document redeclares is discarded before its slots resolve.
        let document_declared = resolved.as_ref().map(|r| declared_by_json(&r.json_schema)).unwrap_or_default();
        let trigger_layers = match self.resolve_trigger_layers(source, &document_declared) {
            Ok(layers) => layers,
            Err(SchemaError::UnresolvedSlots(unresolved)) => {
                let template = resolved.and_then(|document| {
                    document.simplified.map(|root| DocumentTemplate {
                        root,
                        definitions: document.definitions,
                    })
                });
                return Ok(SiteSchema::Template { template, unresolved });
            }
            Err(error) => return Err(error),
        };

        // Build the merged schema in precedence order: baseline → triggers →
        // document (highest precedence wins). The lowest-precedence layer is the
        // borrowed merge base and is never deep-cloned; only the
        // higher-precedence layers are consumed (owned) by `merge_baseline`. When
        // there is a single layer, it is shared directly (an `Arc` refcount bump)
        // rather than materialized (F29).
        let doc_json: Option<Value> = resolved.as_ref().map(|r| r.json_schema.clone());
        let layers = SchemaLayers {
            document: doc_json.is_some(),
            triggers: trigger_layers.iter().map(|layer| layer.source.clone()).collect(),
            baseline: self.baseline.is_some(),
            registered: registered_layers(&trigger_layers),
            additive: trigger_layers.iter().filter(|layer| layer.additive).count(),
            withheld: trigger_layers.iter().filter(|layer| layer.withheld).count(),
        };

        // The validator cache key is the layered identity of the layers
        // merged, so the merged schema (the baseline alone is hundreds of
        // kilobytes) is never serialized to find its validator.
        let phase_layers = PhaseLayers {
            baseline: self.baseline.as_ref().map(|base| PhaseLayer {
                json: Arc::clone(&base.json_schema),
                digest: base.digest.unwrap_or_else(|| self.cache.canonical_digest_shared(&base.json_schema)),
                source: base.declarations.phase_source(),
            }),
            triggers: trigger_layers
                .iter()
                .map(|layer| PhaseLayer {
                    json: Arc::clone(&layer.json_schema),
                    digest: layer.digest,
                    source: PhaseSource::of_trigger(layer),
                })
                .collect(),
            document: doc_json.as_ref().map(|json| Arc::new(json.clone())),
            document_arm_files,
        };
        let Some((merged_json, digest)) = assemble_layers(
            phase_layers.baseline.as_ref().map(|base| (&base.json, base.digest)),
            &phase_layers.triggers,
            doc_json,
        )?
        else {
            return Ok(SiteSchema::Effective(None));
        };

        // Keep eager-file validation on the same request-scoped candidate plan
        // as expression-side `file_exists` and `frontmatter` resolution.
        let validators = CompiledValidators::build_with_digest(
            &merged_json,
            digest,
            &self.cache,
            Some(&base_dir),
            &self.file_resolution_context,
        )?;
        let origins = build_origin_map_with_triggers(
            resolved.as_ref(),
            &trigger_layers,
            self.baseline.is_some(),
            &merged_json,
        );
        let default_files = Arc::new(build_default_files(resolved.as_ref(), &trigger_layers, &origins));
        let dependencies = build_dependencies(resolved.as_ref(), &trigger_layers);
        let advisories = build_advisories(
            self.baseline.as_ref(),
            &trigger_layers,
            resolved.as_ref(),
        );
        let definitions = resolved.as_ref().map(|r| Arc::clone(&r.definitions)).unwrap_or_default();
        let raw_document = resolved
            .as_ref()
            .filter(|document| document.simplified.is_none())
            .map(|document| SchemaRoot::Single(declarations_of_json_schema(&document.json_schema)));
        let isolated_keys = layered_isolated_keys(self.baseline.as_ref(), &trigger_layers, resolved.as_ref());
        Ok(SiteSchema::Effective(Some(EffectiveSchema {
            simplified: resolved.and_then(|r| r.simplified),
            raw_document,
            baseline_declarations: self.baseline.as_ref().map(|baseline| baseline.declarations.clone()),
            declared_trigger_shapes: trigger_layers
                .iter()
                .map(|layer| {
                    layer
                        .shape
                        .clone()
                        .unwrap_or_else(|| Arc::new(declarations_of_json_schema(&layer.json_schema)))
                })
                .collect(),
            definitions,
            trigger_shapes: trigger_layers.iter().filter_map(|layer| layer.shape.clone()).collect(),
            trigger_unions: trigger_layers
                .iter()
                .filter_map(|layer| Some((layer.shape.clone()?, layer.union_arms.clone()?)))
                .collect(),
            trigger_definitions: trigger_layers
                .iter()
                .filter(|layer| !layer.definitions.is_empty())
                .map(|layer| Arc::clone(&layer.definitions))
                .collect(),
            layers,
            json_schema: merged_json,
            digest: Some(digest),
            origins,
            default_files,
            validators,
            base_dir: Some(base_dir),
            file_ref_fallback_dir: self.cache.file_ref_fallback_dir().map(Path::to_path_buf),
            file_resolution_context: self.file_resolution_context.clone(),
            caller_origins: self.cache.caller_origins().clone(),
            dependencies,
            advisories,
            conversion: OnceLock::new(),
            default_plan: OnceLock::new(),
            layered_definitions: OnceLock::new(),
            raw_declarations: OnceLock::new(),
            isolated_keys,
            phase_layers: Arc::new(phase_layers),
        })))
    }

    /// The templates (schemas holding `{{ … }}` slots) the effective schema
    /// of `source` would have to resolve, for a pre-flight to collect the
    /// reads their slots will make: the document `$schema` layer, then each
    /// matched trigger payload that is a template, in layer order.
    ///
    /// Only the effective schema's slots count: a root trigger payload is
    /// taken without the top-level properties the document `$schema` or a
    /// later matched root trigger redeclares (the selection
    /// [`Self::effective_for`] resolves), and one left with no slot is not
    /// listed. A registered host's matched payload is listed whole, since its
    /// checked layer compares every declaration. An unmatched trigger
    /// contributes nothing.
    ///
    /// Passive with respect to slots: schema files are read as validation
    /// reads them, but no slot is admitted or evaluated and nothing a slot
    /// names is read. The baseline and kind definitions refuse slots. A
    /// `$schema` that fails for any other reason yields nothing here;
    /// validation reports it.
    pub fn pending_templates_for(&self, source: &Markdown) -> Vec<PendingTemplate> {
        if self.user_event_template_prefix(source).is_some() { return Vec::new(); }
        let base_dir = base_dir_for(source, &self.file_resolution_context);
        let schema_roots = self.bare_name_roots();
        let mut templates = Vec::new();
        let mut document_declared: Vec<String> = Vec::new();
        if let Some(value) = source.frontmatter().as_map().get("$schema").cloned() {
            let authored = mentions_slot(&value).then(|| authored_document_schema(source)).flatten();
            match resolve::resolve_authored_schema_with_roots(
                &value,
                authored.as_ref(),
                &base_dir,
                schema_roots,
                &self.file_resolution_context,
            ) {
                Err(SchemaError::UnresolvedSlots(unresolved)) => {
                    if let Some(pending) = unresolved.pending {
                        document_declared = declared_by_template(&pending);
                        templates.push(PendingTemplate { slots: pending.slots().to_vec(), pending });
                    }
                }
                Ok(resolved) => document_declared = declared_by_json(&resolved.json_schema),
                Err(_) => {}
            }
        }
        let document = document_path(source);
        let fm_json = frontmatter_as_json(source);
        let (registered, additive) = self.registered_parts(source);
        let registered_matches = registered
            .as_ref()
            .map(|(profile, matched)| registered_matches(profile, matched))
            .unwrap_or_default();
        let mut matched: Vec<&library_triggers::assemble::ResolvedPayload> = Vec::new();
        if let Some(registry) = self.triggers.as_ref().filter(|registry| registry.payloads().len() == registry.triggers.len()) {
            matched.extend(
                library_triggers::assemble::evaluate_registry(registry, &fm_json, document)
                    .into_iter()
                    .enumerate()
                    .filter(|(_, eval)| eval.matched && eval.trigger.envelope.payload.is_some())
                    .filter(|(idx, eval)| {
                        let root_payload = Some(&registry.payloads()[*idx]);
                        !registered_matches.iter().copied().chain(additive.iter().map(|member| member.trigger())).any(
                            |registered| same_registered_trigger(registered, eval.trigger, root_payload),
                        )
                    })
                    .map(|(idx, _)| &registry.payloads()[idx]),
            );
        }
        // Additive layers sit lowest: every layer above may shadow them.
        let mut higher = document_declared.clone();
        higher.extend(registered_matches.iter().flat_map(|registered| declared_by_payload(&registered.payload)));
        higher.extend(matched.iter().flat_map(|payload| declared_by_payload(payload)));
        for (member, discarded) in additive.iter().zip(additive_discards(&additive, &higher)) {
            let Some(pending) = member.trigger().payload.pending.as_ref().map(|pending| pending.without_properties(&discarded)) else {
                continue;
            };
            if !pending.slots().is_empty() {
                templates.push(PendingTemplate { slots: pending.slots().to_vec(), pending });
            }
        }
        // A registered payload is checked whole, so every slot it holds
        // resolves.
        for registered in &registered_matches {
            if let Some(pending) = registered.payload.pending.as_ref().filter(|pending| !pending.slots().is_empty()) {
                templates.push(PendingTemplate { slots: pending.slots().to_vec(), pending: pending.clone() });
            }
        }
        if matched.is_empty() {
            return templates;
        }
        let declared: Vec<Vec<String>> = matched.iter().map(|payload| declared_by_payload(payload)).collect();
        for (payload, discarded) in matched.iter().zip(discarded_by_higher_layers(&document_declared, &declared)) {
            let Some(pending) = payload.pending.as_ref().map(|pending| pending.without_properties(&discarded)) else {
                continue;
            };
            if !pending.slots().is_empty() {
                templates.push(PendingTemplate { slots: pending.slots().to_vec(), pending });
            }
        }
        templates
    }

    /// The keys `source`'s effective schema marks isolated
    /// ([`EffectiveSchema::isolated_keys`]), found without assembling it:
    /// the configured baseline, every matched registered and root trigger
    /// payload read whole, and the document `$schema`.
    ///
    /// Best effort and passive with respect to slots, so it is safe where the
    /// effective schema is not: a template layer contributes the keys its
    /// template declares isolated without evaluating a slot, and a `$schema`
    /// that cannot be resolved contributes nothing (validation reports it).
    /// A baseline-only document shares the baseline's set.
    #[must_use]
    pub fn isolated_keys_for(&self, source: &Markdown) -> Arc<BTreeSet<String>> {
        let mut found = BTreeSet::new();
        if let Some(value) = source.frontmatter().as_map().get("$schema") {
            let base_dir = base_dir_for(source, &self.file_resolution_context);
            let authored = mentions_slot(value).then(|| authored_document_schema(source)).flatten();
            match resolve::resolve_authored_schema_with_roots(
                value,
                authored.as_ref(),
                &base_dir,
                self.bare_name_roots(),
                &self.file_resolution_context,
            ) {
                Ok(resolved) => found.extend(isolated_keys_in_json(&resolved.json_schema)),
                Err(SchemaError::UnresolvedSlots(unresolved)) => {
                    if let Some((root, _)) = unresolved.pending.as_ref().and_then(|pending| pending.template()) {
                        found.extend(isolated_keys_in_root(root));
                    }
                }
                Err(_) => {}
            }
        }
        let mut payload_keys = |payload: &library_triggers::assemble::ResolvedPayload| {
            found.extend(isolated_keys_in_json(&payload.json_schema));
            if let Some((root, _)) = payload.pending.as_ref().and_then(|pending| pending.template()) {
                found.extend(isolated_keys_in_root(root));
            }
        };
        let (registered, additive) = self.registered_parts(source);
        let registered_matches: Vec<&crate::config::registration::RegisteredTrigger> = registered
            .as_ref()
            .map(|(profile, matched)| registered_matches(profile, matched))
            .unwrap_or_default()
            .into_iter()
            .chain(additive.iter().map(|member| member.trigger()))
            .collect();
        for registered in &registered_matches {
            payload_keys(&registered.payload);
        }
        if let Some(registry) = self.triggers.as_ref().filter(|registry| !registry.is_empty()) {
            let fm_json = frontmatter_as_json(source);
            let pre_resolved = registry.payloads().len() == registry.triggers.len();
            for (idx, eval) in library_triggers::assemble::evaluate_registry(registry, &fm_json, document_path(source))
                .into_iter()
                .enumerate()
                .filter(|(_, eval)| eval.matched && eval.trigger.envelope.payload.is_some())
            {
                let root_payload = pre_resolved.then(|| &registry.payloads()[idx]);
                if registered_matches.iter().any(|registered| same_registered_trigger(registered, eval.trigger, root_payload)) {
                    continue;
                }
                match root_payload {
                    Some(payload) => payload_keys(payload),
                    None => {
                        if let Ok(payload) = library_triggers::assemble::resolve_trigger_payload(
                            eval.trigger,
                            registry.roots.search_paths(),
                            &self.file_resolution_context,
                            registry.sources(),
                        ) {
                            payload_keys(&payload);
                        }
                    }
                }
            }
        }
        let baseline = self.baseline.as_ref().map(|base| &base.isolated_keys);
        match baseline {
            Some(base) if found.is_subset(base) => Arc::clone(base),
            Some(base) => {
                found.extend(base.iter().cloned());
                Arc::new(found)
            }
            None => Arc::new(found),
        }
    }

    /// Takes the matching additive registered triggers (every usable
    /// host's, whichever host is selected), the selected registered host's
    /// checked layer ([`Self::registered_trigger_layers`]), and then the
    /// configured trigger registry (first schema root first) against the
    /// document and resolves each matching payload. Returns the ordered
    /// trigger layers, additive ones lowest. Empty when none applies or
    /// nothing matches.
    ///
    /// A root trigger that is the same file with the same content as a
    /// matched registered trigger (additive or not) is layered once, as the
    /// registered one. An additive template payload resolves without the
    /// top-level properties any higher layer declares.
    ///
    /// A root trigger's template payload resolves without the top-level
    /// properties `document_declared` or a later matched root payload
    /// redeclares ([`discarded_by_higher_layers`]): the merge would replace
    /// them, so their slots are never evaluated. A registered payload is
    /// checked whole, before any higher layer discards a property.
    ///
    /// ## Errors
    ///
    /// [`SchemaError::HostTriggerConflict`] when the host's matched triggers
    /// cannot be layered as one, and every payload resolution error.
    fn resolve_trigger_layers(
        &self,
        source: &Markdown,
        document_declared: &[String],
    ) -> Result<Vec<TriggerLayer>, SchemaError> {
        let (registered, additive) = self.registered_parts(source);
        let registry = self.triggers.as_ref().filter(|registry| !registry.is_empty());
        if registered.is_none() && registry.is_none() && additive.is_empty() {
            return Ok(Vec::new());
        }

        // `$path` judges the document's file; an in-memory source has none.
        let document = document_path(source);

        // Frontmatter snapshot for matching (strip the `$schema` control key).
        let fm_json = frontmatter_as_json(source);

        let mut layers = match &registered {
            Some((profile, matched)) => self.registered_trigger_layers(profile, matched, document)?,
            None => Vec::new(),
        };
        let registered_matches: Vec<&crate::config::registration::RegisteredTrigger> =
            registered.as_ref().map(|(profile, matched)| registered_matches(profile, matched)).unwrap_or_default();

        // Every matched root payload first (passive: a template stays
        // pending), so each layer knows what the layers above it redeclare.
        let mut matched: Vec<MatchedTrigger<'_>> = Vec::new();
        if let Some(registry) = registry {
            // Registries built by `scan` carry pre-resolved payloads; programmatically
            // constructed registries do not and fall back to on-demand resolution.
            let pre_resolved = registry.payloads().len() == registry.triggers.len();

            let evaluations = ValidationStage::Match.time(|| {
                let evaluations = library_triggers::assemble::evaluate_registry(registry, &fm_json, document);
                for eval in evaluations.iter().filter(|eval| eval.matched) {
                    timings::matched_trigger(|| {
                        eval.trigger
                            .source
                            .file_name()
                            .map_or_else(|| eval.trigger.source.to_string(), str::to_owned)
                    });
                }
                evaluations
            });
            for (idx, eval) in evaluations.into_iter().enumerate() {
                // A matcher-only trigger (no `$schema`) layers nothing.
                if !eval.matched || eval.trigger.envelope.payload.is_none() {
                    continue;
                }
                let root_payload = pre_resolved.then(|| &registry.payloads()[idx]);
                // A registered trigger also visible as a root trigger layers
                // once, as the registered one.
                if registered_matches
                    .iter()
                    .copied()
                    .chain(additive.iter().map(|member| member.trigger()))
                    .any(|registered| same_registered_trigger(registered, eval.trigger, root_payload))
                {
                    continue;
                }
                let payload = match root_payload {
                    Some(payload) => std::borrow::Cow::Borrowed(payload),
                    None => std::borrow::Cow::Owned(library_triggers::assemble::resolve_trigger_payload(
                        eval.trigger,
                        registry.roots.search_paths(),
                        &self.file_resolution_context,
                        registry.sources(),
                    )?),
                };
                matched.push((eval.trigger, payload));
            }
        }
        let declared: Vec<Vec<String>> = matched.iter().map(|(_, payload)| declared_by_payload(payload)).collect();
        let discarded = discarded_by_higher_layers(document_declared, &declared);

        // Additive layers sit below every other trigger layer, so each one
        // first gives up what the document, the selected host's layers, a
        // matched root trigger, or a later additive layer declares.
        let mut higher = document_declared.to_vec();
        higher.extend(layers.iter().flat_map(|layer| declared_by_json(&layer.json_schema)));
        higher.extend(declared.iter().flatten().cloned());
        let additive_layers = additive
            .iter()
            .zip(additive_discards(&additive, &higher))
            .map(|(member, discarded)| self.additive_layer(member, &discarded))
            .collect::<Result<Vec<_>, _>>()?;
        layers.splice(0..0, additive_layers);

        for ((trigger, payload), discarded) in matched.iter().zip(discarded) {
            let mut payload: &library_triggers::assemble::ResolvedPayload = payload;
            // Isolation is read from the whole payload, before a higher
            // layer's redeclaration discards any property.
            let mut isolated_keys = isolated_keys_in_json(&payload.json_schema);
            // A matched template payload resolves now, in this document's
            // slot session, and then passes the ordinary payload rules.
            let concrete;
            if let Some(pending) = &payload.pending {
                if let Some((root, _)) = pending.template() {
                    isolated_keys.extend(isolated_keys_in_root(root));
                }
                concrete = self.resolve_pending_payload(
                    trigger,
                    &pending.without_properties(&discarded),
                    library_triggers::assemble::PayloadForm::Object,
                )?;
                payload = &concrete;
            }
            // A prepared payload's digest was generated with it; any other is
            // hashed once per allocation (a template's once per resolution).
            let digest = payload.digest.unwrap_or_else(|| self.cache.canonical_digest_shared(&payload.json_schema));
            layers.push(TriggerLayer {
                source: trigger.source.clone(),
                json_schema: payload.json_schema.clone(),
                digest,
                shape: payload.shape.clone(),
                union_arms: None,
                definitions: Arc::clone(&payload.definitions),
                dependencies: payload.dependencies.clone(),
                advisories: payload.advisories.clone(),
                default_files: payload.default_files.clone(),
                contested_defaults: payload.contested_defaults.clone(),
                registered: None,
                isolated_keys,
                additive: false,
                withheld: false,
            });
        }
        Ok(layers)
    }

    /// The layer of the matching additive registered trigger `member`. A
    /// template payload resolves without the `discarded` properties a higher
    /// layer declares, so their slots are never evaluated. A template whose
    /// every slot fills a `suggest(...)` list and that this pass cannot
    /// resolve (no session, a passive or pins-only one, a read nobody
    /// granted) is layered with no suggestions, an ordinary type.
    ///
    /// ## Errors
    ///
    /// A template's resolution error.
    fn additive_layer(
        &self,
        member: &crate::config::registration::AdditiveMember,
        discarded: &[String],
    ) -> Result<TriggerLayer, SchemaError> {
        let registered = member.trigger();
        let mut payload = std::borrow::Cow::Borrowed(&registered.payload);
        let mut withheld = false;
        if let Some(pending) = &registered.payload.pending {
            let pending = pending.without_properties(discarded);
            let form = library_triggers::assemble::PayloadForm::Object;
            let resolved = match self.resolve_registered_pending(registered, &pending, form) {
                // A layer that only advises never stops a document: a
                // template this pass cannot resolve (no session, a passive
                // or pins-only one, a read nobody granted) suggests nothing.
                Err(error) if suggestions_unavailable(&error) => match pending.without_suggestions() {
                    Some(Ok(bare)) => {
                        withheld = true;
                        library_triggers::assemble::finish_file_payload_as(
                            &registered.location,
                            registered.trigger.envelope.payload.as_ref().ok_or(error)?,
                            bare,
                            form,
                        )?
                    }
                    _ => return Err(error),
                },
                other => other?,
            };
            payload = std::borrow::Cow::Owned(resolved);
        }
        let digest = payload.digest.unwrap_or_else(|| self.cache.canonical_digest_shared(&payload.json_schema));
        let mut isolated_keys = isolated_keys_in_json(&registered.payload.json_schema);
        if let Some((root, _)) = registered.payload.pending.as_ref().and_then(|pending| pending.template()) {
            isolated_keys.extend(isolated_keys_in_root(root));
        }
        Ok(TriggerLayer {
            source: registered.trigger.source.clone(),
            json_schema: Arc::clone(&payload.json_schema),
            digest: registered_digest(digest, &member.profile, library_triggers::RegistrationMode::Additive),
            shape: payload.shape.clone(),
            union_arms: None,
            definitions: Arc::clone(&payload.definitions),
            dependencies: payload.dependencies.clone(),
            advisories: payload.advisories.clone(),
            default_files: payload.default_files.clone(),
            contested_defaults: payload.contested_defaults.clone(),
            registered: None,
            isolated_keys,
            additive: true,
            withheld,
        })
    }

    /// [`Self::resolve_pending_payload`] for a registered trigger, which
    /// resolves from its bundle location: the installed file, or an embedded
    /// bundle's virtual path.
    fn resolve_registered_pending(
        &self,
        registered: &crate::config::registration::RegisteredTrigger,
        pending: &simplified_schema::slots::PendingSchema,
        form: library_triggers::assemble::PayloadForm,
    ) -> Result<library_triggers::assemble::ResolvedPayload, SchemaError> {
        let mut trigger = registered.trigger.clone();
        trigger.source = TriggerSource::File(registered.location.clone());
        self.resolve_pending_payload(&trigger, pending, form)
    }

    /// The registered host `profile`'s layers for the triggers at `matched`:
    /// its checked layer
    /// ([`checked_layer`](crate::config::registration::RegisteredHostProfile::checked_layer)),
    /// one trigger layer per contributing payload with every declaration
    /// another payload won removed, the root union last. A template payload
    /// resolves whole in this document's slot session first, and the check
    /// over it is not memoized.
    ///
    /// ## Errors
    ///
    /// [`SchemaError::HostTriggerConflict`] for `document`, or a template's
    /// resolution error.
    fn registered_trigger_layers(
        &self,
        profile: &Arc<crate::config::registration::RegisteredHostProfile>,
        matched: &[usize],
        document: Option<&Path>,
    ) -> Result<Vec<TriggerLayer>, SchemaError> {
        use crate::config::registration::merge;
        let contributing: Vec<(usize, &crate::config::registration::RegisteredTrigger)> = registered_matches_indexed(profile, matched);
        if contributing.is_empty() {
            return Ok(Vec::new());
        }
        let resolved: Vec<std::borrow::Cow<'_, library_triggers::assemble::ResolvedPayload>> = contributing
            .iter()
            .map(|(_, registered)| match &registered.payload.pending {
                Some(pending) => self
                    .resolve_registered_pending(
                        registered,
                        &pending.without_properties(&[]),
                        library_triggers::assemble::PayloadForm::ObjectOrUnion,
                    )
                    .map(std::borrow::Cow::Owned),
                None => Ok(std::borrow::Cow::Borrowed(&registered.payload)),
            })
            .collect::<Result<_, _>>()?;
        let checked = if contributing.iter().any(|(_, registered)| registered.payload.pending.is_some()) {
            let inputs: Vec<merge::MatchedPayload<'_>> = contributing
                .iter()
                .zip(&resolved)
                .map(|((index, registered), payload)| merge::MatchedPayload { trigger: *index, file: &registered.location, payload })
                .collect();
            merge::check(&inputs).map(Arc::new)
        } else {
            profile.checked_layer(matched)
        }
        .map_err(|conflict| conflict.into_error(profile, document))?;

        let mut layers = Vec::with_capacity(checked.payloads.len());
        for part in &checked.payloads {
            let Some(position) = contributing.iter().position(|(index, _)| *index == part.trigger) else { continue };
            let (registered, payload) = (contributing[position].1, &resolved[position]);
            // The payload itself keeps its prepared or memoized digest; a
            // pruned copy is hashed once per allocation.
            let digest = if Arc::ptr_eq(&part.json_schema, &payload.json_schema) {
                payload.digest.unwrap_or_else(|| self.cache.canonical_digest_shared(&payload.json_schema))
            } else {
                self.cache.canonical_digest_shared(&part.json_schema)
            };
            layers.push(TriggerLayer {
                source: registered.trigger.source.clone(),
                json_schema: Arc::clone(&part.json_schema),
                digest: registered_digest(digest, profile, library_triggers::RegistrationMode::Identifying),
                shape: part.shape.clone().or_else(|| {
                    part.union_arms
                        .as_deref()
                        .map(|arms| Arc::new(simplified_schema::root_union_property_shape(arms, &Value::Null)))
                }),
                union_arms: part.union_arms.clone(),
                definitions: Arc::clone(&payload.definitions),
                dependencies: payload.dependencies.clone(),
                advisories: payload.advisories.clone(),
                default_files: payload.default_files.clone(),
                contested_defaults: payload.contested_defaults.clone(),
                registered: Some(Arc::clone(profile)),
                // The unpruned payload: the checked layer removes the
                // declarations another payload won.
                isolated_keys: isolated_keys_in_json(&payload.json_schema),
                additive: false,
                withheld: false,
            });
        }
        Ok(layers)
    }

    /// The matched trigger `trigger`'s template payload `pending`, resolved
    /// through the slot session and checked as a payload. A payload left
    /// with no slot (every one sat under a discarded property) resolves
    /// without the session and reads nothing a slot names.
    ///
    /// ## Errors
    ///
    /// [`SchemaError::UnresolvedSlots`] without a session; the resolution's
    /// failure, positioned at the slot in the trigger's files; or a payload
    /// rule the resolved schema breaks.
    fn resolve_pending_payload(
        &self,
        trigger: &library_triggers::LoadedTrigger,
        pending: &simplified_schema::slots::PendingSchema,
        form: library_triggers::assemble::PayloadForm,
    ) -> Result<library_triggers::assemble::ResolvedPayload, SchemaError> {
        let (TriggerSource::File(source), Some(payload)) = (&trigger.source, trigger.envelope.payload.as_ref()) else {
            return Err(SchemaError::UnresolvedSlots(Box::new(simplified_schema::UnresolvedSlots::new(
                pending.slots().to_vec(),
            ))));
        };
        if pending.slots().is_empty() {
            return library_triggers::assemble::finish_file_payload_as(source, payload, pending.resolve_without_slots()?, form);
        }
        // The omitted properties are part of the identity: the same files
        // and slots resolve to a different schema without them.
        let identity = format!(
            "trigger\0{}\0{}\0{}",
            biscuit_file::to_forward_slash_string(source),
            serde_json::to_string(payload).unwrap_or_default(),
            pending.omitted_properties().join("\0")
        );
        let mut unresolved = simplified_schema::UnresolvedSlots::new(pending.slots().to_vec());
        unresolved.pending = Some(pending.clone());
        let resolved = self.resolve_template(SchemaError::UnresolvedSlots(Box::new(unresolved)), &identity)?;
        library_triggers::assemble::finish_file_payload_as(source, payload, resolved, form)
    }

    /// Validates a document's frontmatter, returning a [`ValidationReport`].
    ///
    /// When the document has no `$schema` and no baseline is configured,
    /// the report is vacuously valid with `schema = None`.
    ///
    /// ## Errors
    ///
    /// Returns [`SchemaError`] when schema resolution or validator
    /// construction fails. Validation problems (the schema compiled but the
    /// frontmatter didn't satisfy it) are reported via
    /// [`ValidationReport::problems`] rather than this error path.
    pub fn validate(&self, source: &Markdown) -> Result<ValidationReport, SchemaError> {
        self.validate_prepared(source, None, bound_operands::FlagOrigin::Input).map(|(report, _)| report)
    }

    /// Validates a Markdown document using the caller's shared authored
    /// position map. The map can defer construction until a problem needs
    /// a coordinate.
    ///
    /// ## Errors
    ///
    /// See [`Self::validate`].
    pub fn validate_with_source_positions(
        &self, source: &Markdown, positions: &PositionMap,
    ) -> Result<ValidationReport, SchemaError> {
        self.validate_located(source, Judgment::Unphased, bound_operands::FlagOrigin::Input, ProblemPositions::Built(positions))
            .map(|(report, _, _)| report)
    }

    /// [`Self::validate`] (or [`Self::validate_for_phase`] at `phase`) of a
    /// document whose frontmatter composition already completed, whose
    /// lifecycle `no_error` flags count as written only where `authored`
    /// holds one at the same place, as in
    /// [`EffectiveSchema::validate_completed`].
    pub(crate) fn validate_with_authored(
        &self,
        source: &Markdown,
        phase: Option<SchemaPhase>,
        authored: &Value,
    ) -> Result<ValidationReport, SchemaError> {
        self.validate_prepared(source, phase, bound_operands::FlagOrigin::Authored(authored)).map(|(report, _)| report)
    }

    /// [`Self::validate_with_authored`] at [`SchemaPhase::Launch`] for an
    /// agent prompt: the document's effective schema is selected from its
    /// frontmatter as it stands, then judged as
    /// [`EffectiveSchema::validate_prompt_launch_completed`] judges, with the
    /// top-level keys in `document_keys` counted as the document's own.
    /// Returns the report and the placeholders it treated as absent.
    pub(crate) fn validate_prompt_launch_with_authored(
        &self,
        source: &Markdown,
        authored: &Value,
        document_keys: &BTreeSet<String>,
    ) -> Result<(ValidationReport, BTreeSet<String>), SchemaError> {
        self.validate_located(
            source,
            Judgment::PromptLaunch(document_keys),
            bound_operands::FlagOrigin::Authored(authored),
            ProblemPositions::deferred(source),
        )
        .map(|(report, _, placeholders)| (report, placeholders))
    }

    /// [`Self::validate`], also returning what preparing the effective schema
    /// found, from the same preparation.
    ///
    /// A caller that words its outcome by which schema layers applied (`md
    /// schema validate`'s success line) reads [`PreparationSummary::layers`]
    /// instead of preparing the schema a second time with
    /// [`Self::effective_for`].
    ///
    /// ## Errors
    ///
    /// See [`Self::validate`].
    pub fn validate_summarized(
        &self,
        source: &Markdown,
    ) -> Result<(ValidationReport, PreparationSummary), SchemaError> {
        self.validate_prepared(source, None, bound_operands::FlagOrigin::Input)
    }

    /// [`Self::validate`], also returning the request's stage timings.
    ///
    /// The result is exactly what [`Self::validate`] returns; timings are
    /// returned on failure too, covering the work done before it stopped.
    /// Trigger discovery done by [`Self::with_trigger_discovery`] is not part
    /// of this call (see [`ValidationTimings`]).
    pub fn validate_timed(&self, source: &Markdown) -> (Result<ValidationReport, SchemaError>, ValidationTimings) {
        ValidationTimings::record(|| self.validate(source))
    }

    /// Validates a document's frontmatter at a runtime [`SchemaPhase`].
    ///
    /// The phase-aware twin of [`Self::validate`]: the same effective schema
    /// resolution, judged through
    /// [`EffectiveSchema::validate_for_phase_with_positions`].
    ///
    /// ## Errors
    ///
    /// See [`Self::validate`].
    pub fn validate_for_phase(
        &self,
        source: &Markdown,
        phase: SchemaPhase,
    ) -> Result<ValidationReport, SchemaError> {
        self.validate_prepared(source, Some(phase), bound_operands::FlagOrigin::Input).map(|(report, _)| report)
    }

    /// The one place a document's [`ValidationReport`] is produced: prepares
    /// the effective schema once and judges the frontmatter against it,
    /// unphased or at `phase`. Every document-level validation entry point
    /// delegates here.
    ///
    /// Source positions are built only when the report holds a problem, once,
    /// and shared by all of its problems ([`positions::ProblemPositions`]).
    ///
    /// `origin` tells which lifecycle flags of the frontmatter were written
    /// ([`bound_operands::FlagOrigin`]).
    fn validate_prepared(
        &self,
        source: &Markdown,
        phase: Option<SchemaPhase>,
        origin: bound_operands::FlagOrigin<'_>,
    ) -> Result<(ValidationReport, PreparationSummary), SchemaError> {
        let judgment = phase.map_or(Judgment::Unphased, Judgment::Phase);
        self.validate_located(source, judgment, origin, ProblemPositions::deferred(source))
            .map(|(report, summary, _)| (report, summary))
    }

    /// The report, the preparation summary, and the launch placeholders a
    /// [`Judgment::PromptLaunch`] treated as absent (empty for any other).
    fn validate_located(
        &self, source: &Markdown, judgment: Judgment<'_>, origin: bound_operands::FlagOrigin<'_>,
        positions: ProblemPositions<'_>,
    ) -> Result<(ValidationReport, PreparationSummary, BTreeSet<String>), SchemaError> {
        let frontmatter_value = if self.user_event_template_prefix(source).is_some() {
            Value::Object(source.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect())
        } else {
            frontmatter_as_json(source)
        };
        let effective = self.effective_for(source)?;
        let summary = PreparationSummary {
            layers: effective.as_ref().map(|effective| effective.layers.clone()).unwrap_or_default(),
            dependencies: effective.as_ref().map(|effective| effective.dependencies.clone()).unwrap_or_default(),
        };
        let mut placeholders = BTreeSet::new();
        let mut report = match (effective, judgment) {
            (Some(effective), Judgment::Unphased) => {
                effective.validate_converted(&frontmatter_value, &frontmatter_value, &positions, origin)
            }
            (Some(effective), Judgment::Phase(phase)) => {
                effective.validate_for_phase_located(&frontmatter_value, &positions, phase, origin)?
            }
            (Some(effective), Judgment::PromptLaunch(document_keys)) => {
                let judged =
                    effective.judge_prompt_launch(&frontmatter_value, &frontmatter_value, document_keys, &positions, origin)?;
                placeholders = judged.placeholders;
                judged.report
            }
            (None, _) => ValidationReport::vacuous(),
        };
        if let Err(error) = self.prepare_user_event_template(source) {
            report.valid = false;
            let position = crate::config::load::line_column(source.loaded_text().unwrap_or(source.content()), error.offset);
            let pointer = if error.path.starts_with('/') { error.path.clone() } else {
                error.path.split('.').filter(|segment| !segment.is_empty())
                    .map(|segment| format!("/{}", segment.replace('~', "~0").replace('/', "~1"))).collect()
            };
            report.problems.push(ValidationProblem {
                validator_words_end: None,
                supplier: None,
                instance_path: JsonPointer::parse(&pointer), path: pointer,
                message: error.to_string(), kind: ValidationProblemKind::Invalid,
                property: None, line: Some(position.line as u32), column: Some(position.column as u32),
                arm_index: None, description: None, code: ValidationProblemCode::KindCheck,
                schema_path: None, evidence: None, offending_property: None,
                offending_properties: Vec::new(), file_reference: None, caller_file: None,
                default: None, hint: None,
            });
        }
        report.trigger_findings = self.discovery_findings().to_vec();
        Ok((report, summary, placeholders))
    }

    /// Returns a shared reference to the underlying validator cache. Useful
    /// for sharing the cache between subsystems (e.g. a long-running CLI).
    pub fn cache(&self) -> &ValidatorCache {
        &self.cache
    }

    /// Detects a [`SchemaRoot`] from one or more documents through this
    /// instance's context, which must admit every source (see
    /// [`detect::detect_from_document`]); use
    /// [`detect::detect_schema_with_contexts`] for documents that each carry
    /// their own context. See [`detect::detect_schema`] for the algorithm.
    pub fn detect(&self, sources: &[&Markdown], opts: DetectOptions) -> SchemaRoot {
        detect::detect_schema(sources, opts, &self.file_resolution_context)
    }
}

fn schema_declares_property(root: &Value, schema: &Value, name: &str, depth: usize) -> bool {
    // Bounds a `$ref` cycle; real schemas nest a handful of levels.
    const MAX_DEPTH: usize = 32;
    let Some(object) = schema.as_object() else {
        return false;
    };
    if depth > MAX_DEPTH {
        return false;
    }
    if object
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|properties| properties.contains_key(name))
    {
        return true;
    }
    if object
        .get("patternProperties")
        .and_then(Value::as_object)
        .is_some_and(|patterns| {
            patterns
                .keys()
                .any(|pattern| regex::Regex::new(pattern).is_ok_and(|re| re.is_match(name)))
        })
    {
        return true;
    }
    let arms = ["allOf", "anyOf", "oneOf"]
        .into_iter()
        .filter_map(|key| object.get(key).and_then(Value::as_array))
        .flatten()
        .chain(["if", "then", "else"].into_iter().filter_map(|key| object.get(key)));
    // The compiled schema already resolved every reference, so a chain that
    // fails here declares nothing rather than failing the query.
    let referenced = scope::SchemaScope::new(root)
        .chain(schema, "")
        .map(|hops| hops.into_iter().skip(1).collect::<Vec<_>>())
        .unwrap_or_default();
    arms.chain(referenced)
        .any(|arm| schema_declares_property(root, arm, name, depth + 1))
}

/// The document layer of a schema whose slots are still pending: its
/// expanded SimplifiedSchema root and the definitions its references point
/// into. For declarations only; nothing validates against it.
#[derive(Debug, Clone)]
pub struct DocumentTemplate {
    pub root: SchemaRoot,
    pub definitions: Arc<DefinitionTable>,
}

/// What [`DarkmatterSchemas::site_schema_for`] types a document's
/// expressions against.
#[derive(Clone)]
#[allow(
    clippy::large_enum_variant,
    reason = "the resolved schema is the common case and is returned by value, as `effective_for` returns it"
)]
pub enum SiteSchema {
    /// The resolved effective schema; `None` when the document has none.
    Effective(Option<EffectiveSchema>),
    /// A layer still holds unresolved slots. `template` is the document
    /// layer's SimplifiedSchema root (`None` when that layer has none), and
    /// `unresolved` the error [`DarkmatterSchemas::effective_for`] returns.
    Template {
        template: Option<DocumentTemplate>,
        unresolved: Box<simplified_schema::UnresolvedSlots>,
    },
}

/// The fully-resolved schema for a document.
#[derive(Clone)]
pub struct EffectiveSchema {
    /// The SimplifiedSchema projection of the **authored** document schema
    /// (`$schema`, or the operator override) alone. `None` when there is no
    /// document schema, when it was a raw JSON Schema, or when a root union
    /// mixed SimplifiedSchema and JSON Schema arms.
    ///
    /// Baseline and trigger layers are not in it: consumers that mean "the
    /// author's own parameters" (Claudine's prompt parameters, expression
    /// property names, optional-binding materialization) read this field. The
    /// editor's full property shape, with matching trigger payloads layered
    /// in, is [`Self::property_shape`].
    pub simplified: Option<SchemaRoot>,
    /// The projection of an authored document schema [`Self::simplified`] cannot
    /// represent; only [`Self::declared_property_shape`] reads it.
    raw_document: Option<SchemaRoot>,
    /// The baseline this schema was actually assembled with; `None` when it has
    /// none.
    baseline_declarations: Option<BaselineDeclarations>,
    /// Every matching trigger payload in layering order, a raw JSON Schema one
    /// as its projection. [`Self::trigger_shapes`] leaves those out.
    declared_trigger_shapes: Vec<Arc<SchemaShape>>,
    /// The stored named types [`Self::simplified`] reaches through
    /// [`TypeExpr::Ref`]; empty when nothing is stored.
    definitions: Arc<DefinitionTable>,
    /// The object shapes of the matching trigger payloads that have a
    /// SimplifiedSchema projection, in layering order (a later shape wins a
    /// shared top-level property, as it does in [`Self::json_schema`]).
    trigger_shapes: Vec<Arc<SchemaShape>>,
    /// Each registered root-union layer: its every-arm view (the same `Arc`
    /// in [`Self::trigger_shapes`] and `declared_trigger_shapes`) and its
    /// arms, which the frontmatter-aware projections narrow it to.
    trigger_unions: Vec<(Arc<SchemaShape>, Arc<[SchemaShape]>)>,
    /// The non-empty definition tables of the matching trigger payloads,
    /// searched by [`Self::definition`] after [`Self::definitions`].
    trigger_definitions: Vec<Arc<DefinitionTable>>,
    /// The layers merged into [`Self::json_schema`].
    layers: SchemaLayers,
    /// The final Draft 2020-12 JSON Schema used by the validator.
    ///
    /// Held as `Arc<Value>` so the common baseline-only effective schema is
    /// shared from the configured baseline by reference rather than deep-cloned
    /// per resolution (F29). Derefs to `&Value` transparently at read sites.
    pub json_schema: Arc<Value>,
    /// The identity [`Self::json_schema`]'s validators and conversion plan
    /// are cached under: the layered identity of the layers it was merged
    /// from (and the phase it was projected to). `None` for a schema with no
    /// tracked provenance, which is found by its canonical hash.
    digest: Option<SchemaDigest>,
    /// Per-top-level-property origins (document vs baseline vs referenced
    /// file), so diagnostics can point `relatedInformation` at the schema
    /// source (R-5 Priority 2). For a root union, each key any arm declares,
    /// attributed to the highest layer declaring it in any arm.
    pub origins: SchemaOriginMap,
    /// Where each default is declared: see [`DefaultSites`].
    default_files: Arc<DefaultSites>,
    validators: CompiledValidators,
    /// Prompt document directory used to reproduce the validator's
    /// document-first, then repository-relative candidate plan in diagnostics.
    base_dir: Option<PathBuf>,
    /// Captured launch-area metadata retained for file-reference diagnostics.
    file_ref_fallback_dir: Option<PathBuf>,
    /// The request's context, used by eager-file normalization.
    file_resolution_context: biscuit_file::FileResolutionContext,
    /// Caller-supplied properties and their origins, for the `match()`
    /// judgment of a phase's rebuilt validators.
    caller_origins: validate::CallerOrigins,
    /// Resolved paths of the files this schema depends on: the sorted,
    /// deduplicated union of the document `$schema`'s `Name@file`/`@this` imports
    /// (Feature B), its `example(...)` artifacts (Feature A), and the referenced
    /// schema files themselves (`$schema: ./schema.yaml` and each root-union
    /// string arm). Empty when the document has an inline `$schema` mapping with
    /// no imports/examples, or no `$schema` at all.
    ///
    /// Contract: these are dependency edges of the effective schema — a change to
    /// any listed file's *content* (with the document text and schema config
    /// otherwise unchanged) must invalidate a cached [`EffectiveSchema`]. The DMLS
    /// overlay cache content-hashes each entry to honor this.
    dependencies: Vec<PathBuf>,
    /// Non-fatal findings produced while resolving the effective schema's
    /// referenced files, sorted and deduplicated by semantic kind and path.
    advisories: Vec<SchemaAdvisory>,
    /// The conversion plan for [`Self::json_schema`], found on first use.
    conversion: OnceLock<Arc<simplified_schema::coerce::ConversionPlan>>,
    /// The default plan for [`Self::json_schema`], compiled on first use (a
    /// schema with a known identity shares it process-wide).
    default_plan: OnceLock<Arc<simplified_schema::DefaultPlan>>,
    /// [`Self::layered_definitions`], merged on first use.
    layered_definitions: OnceLock<Arc<DefinitionTable>>,
    /// [`Self::raw_declarations`], projected on first use.
    raw_declarations: OnceLock<Arc<crate::markdown::compose::expression::RawDeclarations>>,
    /// [`Self::isolated_keys`].
    isolated_keys: Arc<BTreeSet<String>>,
    /// The layers [`Self::json_schema`] was merged from, which a phase
    /// projection lowers one by one and merges again.
    phase_layers: Arc<PhaseLayers>,
}

impl EffectiveSchema {
    /// The top-level frontmatter keys a parent never passes to a child
    /// implicitly: every key the baseline, a matched trigger, or the document
    /// schema marks `isolated`. Isolation is sticky, so a layer that
    /// redeclares a key without the marker keeps it isolated.
    ///
    /// Pure to this schema's own layers: a schema assembled without the
    /// baseline does not include the baseline's keys (see
    /// [`darkmatter_baseline_isolated_keys`]).
    #[must_use]
    pub fn isolated_keys(&self) -> &BTreeSet<String> {
        &self.isolated_keys
    }

    /// [`Self::isolated_keys`], shared.
    #[must_use]
    pub fn isolated_keys_shared(&self) -> Arc<BTreeSet<String>> {
        Arc::clone(&self.isolated_keys)
    }

    /// Builds the conversion plan validation uses now, so a prepared schema
    /// judges its first document without building it.
    pub(crate) fn prepare_conversion(&self) {
        self.conversion();
    }

    /// The conversion plan for [`Self::json_schema`].
    fn conversion(&self) -> &simplified_schema::coerce::ConversionPlan {
        self.conversion.get_or_init(|| match self.digest {
            Some(digest) => simplified_schema::coerce::ConversionPlan::for_identity(digest.identity),
            None => simplified_schema::coerce::ConversionPlan::for_hashed(SHARED_VALIDATOR_CACHE.shared_schema_hash(&self.json_schema)),
        })
    }

    /// The default plan for [`Self::json_schema`], compiled once for the
    /// process per schema identity, or per schema content for a schema that
    /// has no identity.
    ///
    /// ## Errors
    ///
    /// The plan's compile error ([`simplified_schema::DefaultPlan::compile`]),
    /// such as conflicting defaults; an error is not remembered.
    fn default_plan(&self) -> Result<&simplified_schema::DefaultPlan, SchemaError> {
        if let Some(plan) = self.default_plan.get() {
            return Ok(plan);
        }
        let plan = match self.digest {
            Some(digest) => simplified_schema::DefaultPlan::for_identity(digest.identity, &self.json_schema, &SHARED_VALIDATOR_CACHE)?,
            // A whole YAML document's kind or `$schema` is prepared again
            // for every document it judges, so the plan is shared by content.
            None => simplified_schema::DefaultPlan::for_identity(
                simplified_schema::validate::SchemaIdentity::canonical(SHARED_VALIDATOR_CACHE.shared_schema_hash(&self.json_schema)),
                &self.json_schema,
                &SHARED_VALIDATOR_CACHE,
            )?,
        };
        Ok(self.default_plan.get_or_init(|| plan))
    }

    /// Converts `instance` against [`Self::json_schema`] as
    /// [`simplified_schema::coerce::coerce_frontmatter_with_pending`] does, reusing this
    /// schema's conversion plan.
    pub fn coerce_frontmatter_with_pending(
        &self,
        instance: &Value,
        composition_pending: &HashSet<String>,
    ) -> simplified_schema::coerce::CoercionOutcome {
        if self.accepts_as_is(instance) {
            return simplified_schema::coerce::CoercionOutcome {
                value: instance.clone(),
                changed: false,
            };
        }
        simplified_schema::coerce::coerce_with_plan(self.conversion(), &self.json_schema, instance, composition_pending)
    }

    /// This schema judging each value at an occurrence (JSON pointer) of the
    /// judged instance from the paired context
    /// ([`validate::CallerOrigins::with_supplied_occurrences`]).
    #[must_use]
    pub(crate) fn with_supplied_occurrences(
        mut self,
        occurrences: impl IntoIterator<Item = (String, biscuit_file::FileResolutionContext)>,
    ) -> Self {
        self.caller_origins = self.caller_origins.with_supplied_occurrences(occurrences);
        self
    }

    /// This schema judging each leaf `files` binds (keyed from the
    /// frontmatter root) from the context that selected its file, as
    /// composition judges it. Pair it with
    /// [`FileValueBindings::operands`](crate::markdown::compose::FileValueBindings::operands):
    /// an absolute operand names the entry, but a relative `match()` glob
    /// still needs the folder of the file that wrote the reference, such as
    /// the schema file that declared a default.
    #[must_use]
    pub fn with_file_values(self, files: &crate::markdown::compose::FileValueBindings) -> Self {
        if files.is_empty() {
            return self;
        }
        self.with_supplied_occurrences(files.pointers().map(|(pointer, file)| (pointer, file.context().clone())))
    }

    /// Whether this schema's own compiled validators accept `instance`
    /// unchanged: such a value is kept, so conversion needs nothing else.
    fn accepts_as_is(&self, instance: &Value) -> bool {
        self.caller_origins.judging(instance, || self.validators.accepts(instance))
    }

    /// Whether this schema declares the top-level frontmatter property `name`:
    /// a `properties` key, a matching `patternProperties` pattern, or either
    /// of those in any root-union, `allOf`, or `if`/`then`/`else` arm
    /// (baseline and trigger layers are already merged in). Declaring is not
    /// requiring; an optional property is declared.
    pub fn declares_top_level_property(&self, name: &str) -> bool {
        schema_declares_property(&self.json_schema, &self.json_schema, name, 0)
    }

    /// The stored named types [`Self::simplified`] reaches through
    /// [`TypeExpr::Ref`] (cyclic ones, and acyclic structured ones a value
    /// reaches), each lowered once under the schema's root `$defs`. Empty
    /// when nothing is stored.
    pub fn definitions(&self) -> &Arc<DefinitionTable> {
        &self.definitions
    }

    /// The definition a [`TypeExpr::Ref`] in [`Self::simplified`], one of
    /// [`Self::trigger_shapes`], or a custom baseline names. A [`DefKey`] identifies one
    /// definition wherever it is reached, so one lookup serves every layer.
    ///
    /// Look a reference up here, not by its `$defs` key: each table's keys
    /// are those of its own lowering, and a trigger payload's keys may have
    /// been re-keyed when its JSON merged under the document's.
    pub fn definition(&self, key: &DefKey) -> Option<&Definition> {
        std::iter::once(&self.definitions)
            .chain(&self.trigger_definitions)
            .chain(self.baseline_definitions())
            .find_map(|table| table.get(key))
    }

    /// One table holding every definition [`Self::definition`] finds: the
    /// document's, then each trigger layer's and a custom baseline's it lacks. A reference from any
    /// layer resolves in it to the body [`Self::definition`] returns, so the
    /// expression type layer looks references up here. Merged on first use;
    /// the document's own table when no other layer adds one.
    pub fn layered_definitions(&self) -> &Arc<DefinitionTable> {
        self.layered_definitions.get_or_init(|| {
            let baseline = self.baseline_definitions().filter(|table| !table.is_empty());
            if self.trigger_definitions.is_empty() && baseline.is_none() {
                return Arc::clone(&self.definitions);
            }
            let mut merged = self.definitions.as_ref().clone();
            for table in self.trigger_definitions.iter().chain(baseline) {
                merged.absorb(table);
            }
            Arc::new(merged)
        })
    }

    fn baseline_definitions(&self) -> Option<&Arc<DefinitionTable>> {
        self.baseline_declarations.as_ref().and_then(BaselineDeclarations::definitions)
    }

    /// The conservative projection of [`Self::json_schema`], the merged
    /// schema of every layer: the declared layer's source for the baseline
    /// and for layers no SimplifiedSchema represents. Projected on first use.
    pub fn raw_declarations(&self) -> &crate::markdown::compose::expression::RawDeclarations {
        self.raw_declarations.get_or_init(|| {
            crate::note_work!(RawDeclarationProjection);
            Arc::new(crate::markdown::compose::expression::RawDeclarations::from_json_schema(&self.json_schema))
        })
    }

    /// The files this schema depends on (imports + examples + the referenced
    /// schema files themselves), as resolved absolute/canonical paths, sorted and
    /// deduplicated. Empty when the document has an inline `$schema` mapping with
    /// no imports/examples, or no `$schema` at all.
    ///
    /// A change to any of these files' content invalidates this effective schema;
    /// consumers that cache an [`EffectiveSchema`] keyed on document text must
    /// also track these paths' content to stay correct.
    pub fn dependencies(&self) -> &[PathBuf] {
        &self.dependencies
    }

    /// The layers merged into this schema: the document's own schema, the
    /// matching triggers, and the baseline.
    #[must_use]
    pub fn layers(&self) -> &SchemaLayers {
        &self.layers
    }

    /// Non-fatal findings discovered while resolving this effective schema.
    pub fn advisories(&self) -> &[SchemaAdvisory] {
        &self.advisories
    }

    /// The object shapes of the matching trigger payloads, in layering order.
    /// A raw JSON Schema payload has no shape and is absent here, though it
    /// still validates through [`Self::json_schema`]. A registered root union
    /// is the view of every arm, merged
    /// ([`simplified_schema::root_union_property_shape`]): a declaration all
    /// arms share as written, and each branch key with its arms' atoms.
    pub fn trigger_shapes(&self) -> &[Arc<SchemaShape>] {
        &self.trigger_shapes
    }

    /// `shapes` with each root-union view narrowed to the arms `frontmatter`
    /// admits; borrowed when no union layered.
    fn narrowed_trigger_shapes<'a>(
        &self,
        shapes: &'a [Arc<SchemaShape>],
        frontmatter: &Value,
    ) -> std::borrow::Cow<'a, [Arc<SchemaShape>]> {
        if self.trigger_unions.is_empty() || frontmatter.is_null() {
            return std::borrow::Cow::Borrowed(shapes);
        }
        shapes
            .iter()
            .map(|shape| match self.trigger_unions.iter().find(|(view, _)| Arc::ptr_eq(view, shape)) {
                Some((_, arms)) => Arc::new(simplified_schema::root_union_property_shape(arms, frontmatter)),
                None => Arc::clone(shape),
            })
            .collect()
    }

    /// The top-level property shape an editor projects for this document: the
    /// Darkmatter base properties, then each `extension_shapes` entry, then
    /// the matching trigger payloads, then the authored document schema.
    ///
    /// A later layer replaces an earlier layer's whole definition of a shared
    /// top-level property — the per-property precedence validation applies
    /// when it merges the same layers into [`Self::json_schema`], so an
    /// authored redeclaration wins over a trigger's. Root unions and
    /// `frontmatter` behave as in [`effective_property_shape`], a registered
    /// host's root-union payload included.
    ///
    /// The base is always the compiled baseline, whatever this schema was
    /// assembled with: this is the editor's projection. A request that selects its
    /// baseline reads [`Self::declared_property_shape`].
    pub fn property_shape(&self, extension_shapes: &[SchemaShape], frontmatter: &Value) -> SchemaShape {
        frontmatter_shape::layered_property_shape(
            extension_shapes,
            &self.narrowed_trigger_shapes(&self.trigger_shapes, frontmatter),
            self.simplified.as_ref(),
            frontmatter,
        )
    }

    /// The top-level properties this schema itself declares, in the layers
    /// [`Self::json_schema`] merges: the baseline it was assembled with (custom,
    /// compiled, or none), the matching triggers, then the document.
    ///
    /// A layer with no SimplifiedSchema projection contributes what its JSON Schema
    /// proves, so it still replaces a lower layer's declaration of a shared key.
    /// Root unions and `frontmatter` behave as in [`effective_property_shape`],
    /// a registered host's root-union payload included.
    pub fn declared_property_shape(&self, frontmatter: &Value) -> SchemaShape {
        let base = self.baseline_declarations.as_ref().map_or_else(SchemaShape::default, BaselineDeclarations::shape);
        simplified_schema::layered_property_shape(
            base,
            &[],
            &self.narrowed_trigger_shapes(&self.declared_trigger_shapes, frontmatter),
            self.simplified.as_ref().or(self.raw_document.as_ref()),
            frontmatter,
        )
    }

    /// Validates a frontmatter JSON value against this schema. Equivalent to
    /// [`Self::validate_with_positions`] with an empty position map (problems
    /// will carry no line/column information).
    ///
    /// Read-only: the caller's `frontmatter` is never mutated. To rewrite
    /// eager-`file` values to their resolved document-relative paths, call
    /// [`Self::normalize_frontmatter`] explicitly.
    pub fn validate(&self, frontmatter: &Value) -> ValidationReport {
        self.validate_with_positions(frontmatter, &PositionMap::new())
    }

    /// Validates a frontmatter JSON value against this schema, annotating
    /// problems with line/column information drawn from `positions` (see
    /// [`validate::build_position_map`]). For root unions, problems are
    /// attributed to the closest-matching arm and carry the corresponding
    /// `arm_index`.
    ///
    /// The instance is converted against the schema by the conversion core
    /// (see [`simplified_schema::coerce::coerce_frontmatter`]) on a working copy before
    /// validation, so the report reflects post-conversion validity. When some
    /// value cannot convert, every other value that converts on its own is
    /// still converted in the working copy, so the report names only the
    /// values that fail, each with the core's reason. No input is mutated —
    /// eager-`file` values are left in their raw caller-supplied form. To
    /// rewrite them to their resolved document-relative paths, call
    /// [`Self::normalize_frontmatter`] explicitly on an already-valid
    /// instance.
    ///
    /// ## Nested templates
    ///
    /// A `{{ … }}` template below a top-level key, at a place the schema
    /// marks `deferred` (`success: [{pr_list: "{{ fm.count }}"}]` against
    /// `pr_list: number(deferred)`), is supplied only when it is rendered, so
    /// it is accepted without judging its value; nothing is evaluated. Its
    /// literal siblings and the shape of the collection holding it are still
    /// judged: an unknown key, an extra or missing tuple element, or an
    /// invalid literal beside it is reported. A template at an unmarked place,
    /// and malformed template syntax anywhere, is judged as written. A whole
    /// top-level template value is not deferred here (see
    /// [`Self::validate_with_options`]).
    pub fn validate_with_positions(
        &self,
        frontmatter: &Value,
        positions: &PositionMap,
    ) -> ValidationReport {
        self.validate_converted(frontmatter, frontmatter, &ProblemPositions::Built(positions), bound_operands::FlagOrigin::Input)
    }

    /// [`Self::validate_with_positions`] of `frontmatter`, whose templates
    /// are found in `stored`, its form before literal tokens were decoded,
    /// so decoded literal text is never taken for a template.
    fn validate_converted(
        &self,
        frontmatter: &Value,
        stored: &Value,
        positions: &ProblemPositions<'_>,
        origin: bound_operands::FlagOrigin<'_>,
    ) -> ValidationReport {
        let _validate = timings::stage(ValidationStage::Validate);
        let templates = if self.accepts_as_is(frontmatter) {
            simplified_schema::coerce::NestedTemplates::default()
        } else {
            self.nested_templates(stored)
        };
        let candidate = self.converted_candidate(frontmatter, &templates);
        self.validate_instance(candidate, frontmatter, stored, positions, &templates, origin)
    }

    /// `instance` with its defaults applied, through the one default engine
    /// ([`simplified_schema::defaults::prepare_defaults`]): each missing or
    /// `null` property that declares a default is filled, whether or not the
    /// value is already valid. Values at or below one of `templates` are
    /// pending and never filled.
    fn complete<'a>(
        &self,
        instance: std::borrow::Cow<'a, Value>,
        templates: &simplified_schema::coerce::NestedTemplates,
    ) -> Result<simplified_schema::DefaultPreparation<'a>, SchemaError> {
        let mut prepared = simplified_schema::defaults::prepare_defaults(self.default_plan()?, instance, templates)?;
        // A problem with the inserted value names the schema file whose text
        // holds the default: where union arms declare it from different
        // files, the one the arm the completed value matches read it from;
        // else the file a `Name@file` import read it from; else the layer
        // that declared its top-level property.
        for applied in &mut prepared.defaults {
            applied.origin = self.default_files.origin(
                &self.json_schema,
                &self.origins,
                applied.path.segments(),
                &applied.pointer,
                &prepared.candidate,
            );
        }
        Ok(prepared)
    }

    /// The soft candidate of `instance`, in the order
    /// [`simplified_schema::Prepared::validate_soft`] builds it: defaults,
    /// then conversion, then any default the conversion made reachable (a
    /// union arm the converted value selects). Conversion commits a nested
    /// value only once the complete schema accepts it, which a missing
    /// required child would prevent, so defaults go in first. A candidate
    /// the validators accept once its defaults are in needs no conversion.
    fn converted_candidate<'a>(
        &self,
        instance: &'a Value,
        templates: &simplified_schema::coerce::NestedTemplates,
    ) -> Result<simplified_schema::DefaultPreparation<'a>, SchemaError> {
        let before = self.complete(std::borrow::Cow::Borrowed(instance), templates)?;
        if self.accepts_as_is(&before.candidate) {
            return Ok(before);
        }
        let converted =
            simplified_schema::coerce::validation_copy_with_plan(self.conversion(), &self.json_schema, &before.candidate, templates);
        let after = self.complete(std::borrow::Cow::Owned(converted), templates)?;
        let mut defaults = before.defaults;
        if !defaults.is_empty() {
            // Conversion can change the union arm the value matches (a
            // discriminator `"2"` becoming `2`), and with it the declaration
            // an early default is attributed to, so the early defaults are
            // placed again in the converted value to be attributed there.
            let mut bare = after.candidate.clone().into_owned();
            for early in &defaults {
                remove_value_at(&mut bare, early.path.segments());
            }
            let placed = self.complete(std::borrow::Cow::Owned(bare), templates)?;
            for early in &mut defaults {
                if let Some(again) = placed.defaults.iter().find(|again| again.path == early.path) {
                    early.pointer.clone_from(&again.pointer);
                    early.origin.clone_from(&again.origin);
                }
            }
        }
        for late in after.defaults {
            if !defaults.iter().any(|early| early.path == late.path) {
                defaults.push(late);
            }
        }
        Ok(simplified_schema::DefaultPreparation { candidate: after.candidate, defaults })
    }

    /// The defaults that apply to `instance`, a composed frontmatter value,
    /// in the order [`Self::converted_candidate`] finds them: each missing or
    /// `null` property with a default, required or not. Templates this
    /// schema marks `deferred` are pending and nothing below them is filled.
    /// Composition writes these into its working frontmatter; nothing here
    /// mutates.
    ///
    /// ## Errors
    ///
    /// The default engine's [`SchemaError`]: a default that breaks its own
    /// definition, conflicting defaults, or a recursive default.
    pub(crate) fn applied_defaults(&self, instance: &Value) -> Result<Vec<AppliedDefault>, SchemaError> {
        let templates = self.nested_templates(instance);
        self.converted_candidate(instance, &templates).map(|prepared| prepared.defaults)
    }

    /// The effective schema of a whole YAML document: `resolved` alone, with
    /// no baseline and no trigger layer, judging file values from `base_dir`
    /// in `schemas`' context and validator cache.
    pub(crate) fn for_yaml_document(
        resolved: simplified_schema::resolve::ResolvedSchema,
        base_dir: PathBuf,
        schemas: &DarkmatterSchemas,
    ) -> Result<Self, SchemaError> {
        let json_schema = Arc::new(resolved.json_schema.clone());
        let validators =
            CompiledValidators::build(&json_schema, &schemas.cache, Some(&base_dir), &schemas.file_resolution_context)?;
        let origins = build_origin_map_with_triggers(Some(&resolved), &[], false, &json_schema);
        let dependencies = build_dependencies(Some(&resolved), &[]);
        let advisories = resolved.advisories.clone();
        let raw_document =
            resolved.simplified.is_none().then(|| SchemaRoot::Single(declarations_of_json_schema(&resolved.json_schema)));
        let isolated_keys = Arc::new(isolated_keys_in_json(&resolved.json_schema));
        let phase_layers = Arc::new(PhaseLayers { document: Some(Arc::clone(&json_schema)), ..PhaseLayers::default() });
        Ok(Self {
            definitions: Arc::clone(&resolved.definitions),
            simplified: resolved.simplified,
            raw_document,
            baseline_declarations: None,
            declared_trigger_shapes: Vec::new(),
            trigger_shapes: Vec::new(),
            trigger_unions: Vec::new(),
            trigger_definitions: Vec::new(),
            layers: SchemaLayers { document: true, ..SchemaLayers::default() },
            json_schema,
            digest: None,
            origins,
            default_files: Arc::new(DefaultSites {
                files: resolved.default_files,
                contested: resolved.contested_defaults,
                root_patterns: Vec::new(),
            }),
            validators,
            base_dir: Some(base_dir),
            file_ref_fallback_dir: schemas.cache.file_ref_fallback_dir().map(Path::to_path_buf),
            file_resolution_context: schemas.file_resolution_context.clone(),
            caller_origins: schemas.cache.caller_origins().clone(),
            dependencies,
            advisories,
            conversion: OnceLock::new(),
            default_plan: OnceLock::new(),
            layered_definitions: OnceLock::new(),
            raw_declarations: OnceLock::new(),
            isolated_keys,
            phase_layers,
        })
    }

    /// Validates `instance` as data: softly, on a converted copy, with no
    /// template deferred, so a whole-value or nested `{{ … }}` / `$(…)`
    /// string is judged as the text it is. `positions` locates problems.
    pub fn validate_data(&self, instance: &Value, positions: &PositionMap) -> ValidationReport {
        let _validate = timings::stage(ValidationStage::Validate);
        let templates = simplified_schema::coerce::NestedTemplates::default();
        let positions = ProblemPositions::Built(positions);
        let candidate = self.converted_candidate(instance, &templates);
        self.validate_instance(candidate, instance, instance, &positions, &templates, bound_operands::FlagOrigin::Input)
    }

    /// The copy of `instance` [`Self::validate_data`] judges, without the
    /// defaults its preparation applied: `instance` itself when nothing
    /// converts, the softly converted copy otherwise. Conversion runs on the
    /// default-completed candidate (a missing required child would block it),
    /// then each applied default is taken out again, a replaced `null` put
    /// back, so a reader never mistakes a default for a written value (`md
    /// set` writes from this copy). A host that reads a document's meaning
    /// after this schema accepted it (an editor reading a `kind: schema`
    /// document with
    /// [`simplified_schema::parse_selected_standalone_schema_document`])
    /// reads it from this copy, as the kind checks do.
    pub fn data_copy<'a>(&self, instance: &'a Value) -> std::borrow::Cow<'a, Value> {
        let templates = simplified_schema::coerce::NestedTemplates::default();
        let prepared = match self.converted_candidate(instance, &templates) {
            Ok(prepared) => prepared,
            // The verdict reports why the default cannot be applied.
            Err(_) => {
                return std::borrow::Cow::Owned(simplified_schema::coerce::validation_copy_with_plan(
                    self.conversion(),
                    &self.json_schema,
                    instance,
                    &templates,
                ));
            }
        };
        match prepared.candidate {
            std::borrow::Cow::Borrowed(borrowed) => std::borrow::Cow::Borrowed(borrowed),
            std::borrow::Cow::Owned(mut copy) => {
                for applied in prepared.defaults.iter().rev() {
                    let written = applied.path.resolve(instance).value().is_some();
                    withdraw_default(&mut copy, applied.path.segments(), written);
                }
                if copy == *instance { std::borrow::Cow::Borrowed(instance) } else { std::borrow::Cow::Owned(copy) }
            }
        }
    }

    /// Validates a working frontmatter instance at a runtime schema phase.
    ///
    /// SimplifiedSchema phase rules are projected from the already-resolved
    /// schema: `eager` controls when a present value is validated, while
    /// `required` controls whether it must be present. Raw JSON Schema retains
    /// its authored behavior in both phases. The caller's instance and the
    /// effective schema are not mutated.
    ///
    /// ## Errors
    ///
    /// Returns [`SchemaError`] when the phase projection cannot be converted,
    /// merged, or compiled into a validator.
    pub fn validate_for_phase(
        &self,
        frontmatter: &Value,
        phase: SchemaPhase,
    ) -> Result<ValidationReport, SchemaError> {
        self.validate_for_phase_with_positions(frontmatter, &PositionMap::new(), phase)
    }

    /// Validates `completed`, a frontmatter value a schema completion (such
    /// as composition's) already filled with defaults, whose lifecycle was
    /// written as `authored` shows: unphased like [`Self::validate`], or at
    /// `phase` like [`Self::validate_for_phase`].
    ///
    /// Every other entry point judges its instance as authored. Here a
    /// lifecycle `no_error` counts as written only where `authored` holds one
    /// at the same place, so a filled `false` beside `then`, beside a long
    /// form that already has one, or beside `set` is not a placement, as the
    /// lifecycle parser reads it ([`crate::lifecycle::LifecycleParseOptions::authored_values`]).
    /// `Value::Null` means nothing is known to be authored.
    ///
    /// ## Errors
    ///
    /// See [`Self::validate_for_phase`]; never fails without a phase.
    pub fn validate_completed(
        &self,
        completed: &Value,
        authored: &Value,
        phase: Option<SchemaPhase>,
    ) -> Result<ValidationReport, SchemaError> {
        let positions = PositionMap::new();
        let positions = ProblemPositions::Built(&positions);
        let origin = bound_operands::FlagOrigin::Authored(authored);
        match phase {
            Some(phase) => self.validate_for_phase_located(completed, &positions, phase, origin),
            None => Ok(self.validate_converted(completed, completed, &positions, origin)),
        }
    }

    /// Phase-aware validation with source positions attached to problems.
    pub fn validate_for_phase_with_positions(
        &self,
        frontmatter: &Value,
        positions: &PositionMap,
        phase: SchemaPhase,
    ) -> Result<ValidationReport, SchemaError> {
        self.validate_for_phase_located(frontmatter, &ProblemPositions::Built(positions), phase, bound_operands::FlagOrigin::Input)
    }

    /// [`Self::validate_for_phase_with_positions`] locating its problems with
    /// `positions`.
    fn validate_for_phase_located(
        &self,
        frontmatter: &Value,
        positions: &ProblemPositions<'_>,
        phase: SchemaPhase,
        origin: bound_operands::FlagOrigin<'_>,
    ) -> Result<ValidationReport, SchemaError> {
        let projected = self.phase_projection(phase)?;
        Ok(match phase {
            SchemaPhase::Launch => projected.validate_converted(frontmatter, frontmatter, positions, origin),
            // Raw, as `validate_raw` is, but nested templates at `deferred`
            // places are deferred as in every phase.
            SchemaPhase::Completion => {
                let _validate = timings::stage(ValidationStage::Validate);
                let templates = projected.nested_templates(frontmatter);
                let candidate = projected.complete(std::borrow::Cow::Borrowed(frontmatter), &templates);
                projected.validate_instance(candidate, frontmatter, frontmatter, positions, &templates, origin)
            }
        })
    }

    /// Validates `stored`, a frontmatter value as loaded with its literal
    /// tokens still encoded, unphased like [`Self::validate_with_positions`]
    /// or at `phase` like [`Self::validate_for_phase_with_positions`].
    ///
    /// Each token is judged by the text it holds, and that text is data: it
    /// is never deferred as a `{{ … }}` template, whether nested at a
    /// `deferred` place or in a generated lifecycle verb's operand, so a
    /// token holding `{{ fm.count }}` fails a number parameter as `three`
    /// does. A malformed token leaves the value raw; composition reports it.
    /// [`Self::validate_with_options`] judges its instance this way too.
    ///
    /// ## Errors
    ///
    /// See [`Self::validate_for_phase_with_positions`]; never fails without
    /// a phase.
    pub fn validate_stored(
        &self,
        stored: &Value,
        positions: &PositionMap,
        phase: Option<SchemaPhase>,
    ) -> Result<ValidationReport, SchemaError> {
        let projected;
        let schema = match phase {
            Some(phase) => {
                projected = self.phase_projection(phase)?;
                &projected
            }
            None => self,
        };
        Ok(schema.judge_stored(stored, &ProblemPositions::Built(positions), phase == Some(SchemaPhase::Completion)))
    }

    /// [`Self::validate_stored`] against this schema as it is: converted
    /// first, or raw (`completion`) as the completion phase judges.
    fn judge_stored(&self, stored: &Value, positions: &ProblemPositions<'_>, completion: bool) -> ValidationReport {
        let decoded = crate::markdown::literal_token::decode_literal_tokens(stored).ok();
        let decoded = decoded.as_ref().unwrap_or(stored);
        if completion {
            let _validate = timings::stage(ValidationStage::Validate);
            let templates = self.nested_templates(stored);
            let candidate = self.complete(std::borrow::Cow::Borrowed(decoded), &templates);
            self.validate_instance(candidate, decoded, stored, positions, &templates, bound_operands::FlagOrigin::Input)
        } else {
            self.validate_converted(decoded, stored, positions, bound_operands::FlagOrigin::Input)
        }
    }

    /// The launch view of `instance` for an agent prompt: `instance` with
    /// each launch placeholder removed, so the launch verdict treats it as
    /// absent, and the placeholders' keys.
    ///
    /// A top-level key is a placeholder only when all of these hold:
    ///
    /// - `authored` names it, meaning the document's own frontmatter
    ///   supplied the winning value. A value a caller, inherited state, a
    ///   `with` input, or a default supplied is never a placeholder, so a
    ///   supplied `null` keeps its ordinary type check;
    /// - its value is still `null` once this schema's defaults are applied;
    /// - the layer whose declaration wins the key is SimplifiedSchema (a raw
    ///   JSON Schema declaration has no placeholders);
    /// - every still-applicable arm of this schema requires the key and
    ///   rejects `null` for it. An arm that admits `null` (such as
    ///   `unknown(required)`) keeps the `null` as a value. Only a literal
    ///   discriminant with a known, non-`null` value removes an arm from
    ///   consideration; a pending value, an unknown input, or another
    ///   placeholder never does.
    ///
    /// A `null` below a top-level value is never a placeholder. Nothing here
    /// mutates `instance`; this schema, already selected from the instance
    /// with its `null`s in place, stays the schema the candidate is judged
    /// against.
    #[must_use]
    pub fn prompt_launch_instance(&self, instance: &Value, authored: &BTreeSet<String>) -> PromptLaunchInstance {
        let unchanged = || PromptLaunchInstance { candidate: instance.clone(), placeholders: BTreeSet::new() };
        let Value::Object(map) = instance else {
            return unchanged();
        };
        if !map.iter().any(|(key, value)| value.is_null() && authored.contains(key)) {
            return unchanged();
        }
        let templates = self.nested_templates(instance);
        let completed = match self.converted_candidate(instance, &templates) {
            Ok(prepared) => prepared.candidate,
            // The verdict reports the refused default; judge the value as written.
            Err(_) => std::borrow::Cow::Borrowed(instance),
        };
        let placeholders: BTreeSet<String> = map
            .iter()
            .filter(|(key, value)| value.is_null() && authored.contains(*key))
            .filter(|(key, _)| completed.get(key.as_str()).is_some_and(Value::is_null))
            .filter(|(key, _)| self.declares_placeholder(key, &completed))
            .map(|(key, _)| key.clone())
            .collect();
        if placeholders.is_empty() {
            return unchanged();
        }
        let candidate = without_keys(instance, &placeholders);
        PromptLaunchInstance { candidate, placeholders }
    }

    /// Whether top-level `key`, `null` in `completed`, is declared as a
    /// placeholder can stand in for: by a SimplifiedSchema layer, required
    /// and rejecting `null` in every arm `completed` can still select.
    fn declares_placeholder(&self, key: &str, completed: &Value) -> bool {
        if !self.simplified_declaration_wins(key) {
            return false;
        }
        let arms: Vec<(usize, &Validator)> = match &self.validators {
            CompiledValidators::Object(validator) => vec![(0, validator.as_ref())],
            CompiledValidators::RootUnion(validators) => {
                let selected = self
                    .json_schema
                    .get("anyOf")
                    .and_then(Value::as_array)
                    .and_then(|arms| simplified_schema::select_literal_discriminant_arm(arms, completed));
                validators
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| selected.is_none_or(|selected| selected == *index))
                    .map(|(index, validator)| (index, validator.as_ref()))
                    .collect()
            }
        };
        let absent = without_keys(completed, &BTreeSet::from([key.to_string()]));
        !arms.is_empty()
            && arms.iter().all(|(index, validator)| {
                let problems = |instance: &Value| {
                    simplified_schema::validate::collect_arm_problems_with_anchors(
                        validator,
                        instance,
                        simplified_schema::validate::FileRefAnchors::Syntax,
                        *index,
                    )
                };
                let rejects_null = problems(completed).iter().any(|problem| problem.instance_path.segments() == [key]);
                let requires = problems(&absent).iter().any(|problem| {
                    problem.code == ValidationProblemCode::MissingRequired
                        && problem.instance_path.is_empty()
                        && problem.property.as_deref() == Some(key)
                });
                rejects_null && requires
            })
    }

    /// Whether the layer whose declaration of top-level `key` wins is a
    /// SimplifiedSchema one: the document's, else the highest trigger's,
    /// else the baseline's. `false` when no layer declares it.
    fn simplified_declaration_wins(&self, key: &str) -> bool {
        let layers = &self.phase_layers;
        if layers.document.as_deref().is_some_and(|document| declares_property(document, key)) {
            return self.simplified.is_some();
        }
        layers
            .triggers
            .iter()
            .rev()
            .chain(layers.baseline.as_ref())
            .find(|layer| declares_property(&layer.json, key))
            .is_some_and(|layer| !matches!(layer.source, PhaseSource::Raw))
    }

    /// The launch verdict of an agent prompt's stored frontmatter: `stored`
    /// as loaded, literal tokens still encoded (as
    /// [`Self::validate_stored`] reads it), with its launch placeholders
    /// ([`Self::prompt_launch_instance`]) treated as absent, judged at
    /// [`SchemaPhase::Launch`].
    ///
    /// A placeholder for a `required; eager` property is therefore reported
    /// missing, as an absent value is, and one for a deferred property passes;
    /// any other `null` keeps its type check. Unlike every other phase
    /// verdict, an eager `file` value must still name an existing file. The
    /// report's problems are located with `positions`. The completion
    /// contract is unchanged: [`Self::validate_for_phase`] at
    /// [`SchemaPhase::Completion`] still rejects the placeholder.
    ///
    /// ## Errors
    ///
    /// See [`Self::validate_for_phase`].
    pub fn validate_prompt_launch(
        &self,
        stored: &Value,
        authored: &BTreeSet<String>,
        positions: &PositionMap,
    ) -> Result<PromptLaunchReport, SchemaError> {
        let decoded = crate::markdown::literal_token::decode_literal_tokens(stored).ok();
        let decoded = decoded.as_ref().unwrap_or(stored);
        self.judge_prompt_launch(decoded, stored, authored, &ProblemPositions::Built(positions), bound_operands::FlagOrigin::Input)
    }

    /// [`Self::validate_prompt_launch`] of `completed`, a frontmatter value a
    /// schema completion already filled, whose lifecycle flags count as
    /// written only where `authored_flags` holds one, as in
    /// [`Self::validate_completed`].
    ///
    /// ## Errors
    ///
    /// See [`Self::validate_for_phase`].
    pub fn validate_prompt_launch_completed(
        &self,
        completed: &Value,
        authored_flags: &Value,
        authored: &BTreeSet<String>,
    ) -> Result<PromptLaunchReport, SchemaError> {
        let positions = PositionMap::new();
        self.judge_prompt_launch(
            completed,
            completed,
            authored,
            &ProblemPositions::Built(&positions),
            bound_operands::FlagOrigin::Authored(authored_flags),
        )
    }

    /// The prompt launch verdict of `frontmatter`, whose literal tokens are
    /// still encoded in `stored`.
    fn judge_prompt_launch(
        &self,
        frontmatter: &Value,
        stored: &Value,
        authored: &BTreeSet<String>,
        positions: &ProblemPositions<'_>,
        origin: bound_operands::FlagOrigin<'_>,
    ) -> Result<PromptLaunchReport, SchemaError> {
        let PromptLaunchInstance { candidate, placeholders } = self.prompt_launch_instance(frontmatter, authored);
        let stored = without_keys(stored, &placeholders);
        let projected = self.phase_projection_with(SchemaPhase::Launch, FileChecks::Canonical)?;
        let report = projected.validate_converted(&candidate, &stored, positions, origin);
        Ok(PromptLaunchReport { report, placeholders })
    }

    /// Converts `instance` as [`Self::coerce_frontmatter_with_pending`] does,
    /// against the canonical launch candidate of an agent prompt: its
    /// placeholders ([`Self::prompt_launch_instance`]) are left out, so the
    /// result never holds them, and a deferred property's absence does not
    /// keep the other values from converting. Falls back to the unphased
    /// conversion when the launch projection cannot be assembled; the verdict
    /// reports that failure.
    pub(crate) fn coerce_prompt_launch(
        &self,
        instance: &Value,
        authored: &BTreeSet<String>,
        composition_pending: &HashSet<String>,
    ) -> simplified_schema::coerce::CoercionOutcome {
        let PromptLaunchInstance { candidate, .. } = self.prompt_launch_instance(instance, authored);
        match self.phase_projection_with(SchemaPhase::Launch, FileChecks::Canonical) {
            Ok(projected) => projected.coerce_frontmatter_with_pending(&candidate, composition_pending),
            Err(_) => self.coerce_frontmatter_with_pending(instance, composition_pending),
        }
    }

    /// This schema projected to `phase`'s presence rules and made passive:
    /// an eager `file` value is judged as a reference and never probed.
    fn phase_projection(&self, phase: SchemaPhase) -> Result<Self, SchemaError> {
        self.phase_projection_with(phase, FileChecks::Passive)
    }

    /// This schema projected to `phase`'s presence rules, its eager `file`
    /// checks kept or made passive as `files` says. The two candidates are
    /// compiled under different identities whenever their schemas differ
    /// ([`phase_json_schema`]).
    fn phase_projection_with(&self, phase: SchemaPhase, files: FileChecks) -> Result<Self, SchemaError> {
        let _resolve = timings::stage(ValidationStage::Resolve);
        // The projection changes only which properties each object lists in
        // `required`; the AST and definitions keep their authored markers, so
        // later presence and value-type questions read the declaration.
        let projected_document = match (&self.phase_layers.document, &self.simplified) {
            (Some(json), Some(simplified)) => {
                Some(phase::merge_with_effective(json, phase::lower(simplified, &self.definitions, phase)?)?)
            }
            (Some(json), None) => Some(json.as_ref().clone()),
            (None, _) => None,
        };
        let (json_schema, digest) =
            phase_json_schema(&self.json_schema, self.digest, &self.phase_layers, projected_document, phase, files)?;
        let mut cache = document_validator_cache().with_caller_origins(self.caller_origins.clone());
        if let Some(fallback) = self.file_ref_fallback_dir.as_deref() {
            cache = cache.with_file_ref_fallback_dir(fallback);
        }
        let validators = match digest {
            Some(digest) => CompiledValidators::build_with_digest(
                &json_schema,
                digest,
                &cache,
                self.base_dir.as_deref(),
                &self.file_resolution_context,
            )?,
            None => CompiledValidators::build(&json_schema, &cache, self.base_dir.as_deref(), &self.file_resolution_context)?,
        };
        let projected = Self {
            simplified: self.simplified.clone(),
            raw_document: self.raw_document.clone(),
            baseline_declarations: self.baseline_declarations.clone(),
            declared_trigger_shapes: self.declared_trigger_shapes.clone(),
            definitions: Arc::clone(&self.definitions),
            trigger_shapes: self.trigger_shapes.clone(),
            trigger_unions: self.trigger_unions.clone(),
            trigger_definitions: self.trigger_definitions.clone(),
            layers: self.layers.clone(),
            json_schema,
            digest,
            origins: self.origins.clone(),
            default_files: Arc::clone(&self.default_files),
            validators,
            base_dir: self.base_dir.clone(),
            file_ref_fallback_dir: self.file_ref_fallback_dir.clone(),
            file_resolution_context: self.file_resolution_context.clone(),
            caller_origins: self.caller_origins.clone(),
            dependencies: self.dependencies.clone(),
            advisories: self.advisories.clone(),
            conversion: OnceLock::new(),
            default_plan: OnceLock::new(),
            layered_definitions: OnceLock::new(),
            raw_declarations: OnceLock::new(),
            isolated_keys: Arc::clone(&self.isolated_keys),
            phase_layers: Arc::clone(&self.phase_layers),
        };
        Ok(projected)
    }

    /// Validates a frontmatter JSON value against this schema **without any
    /// type coercion** — the raw repair-analysis companion to
    /// [`Self::validate_with_positions`]. Equivalent to
    /// [`Self::validate_raw_with_positions`] with an empty position map.
    ///
    /// Coercion hides exactly the mismatches format-preserving repair exists
    /// for (e.g. the number `1.2` coerces to the string `"1.2"`, silently
    /// losing the authored `1.20`), so repair analysis must validate the
    /// instance as parsed. Read-only: the caller's value is never mutated.
    pub fn validate_raw(&self, frontmatter: &Value) -> ValidationReport {
        self.validate_raw_with_positions(frontmatter, &PositionMap::new())
    }

    /// Validates like [`Self::validate_raw`], annotating problems with
    /// line/column information drawn from `positions`.
    pub fn validate_raw_with_positions(
        &self,
        frontmatter: &Value,
        positions: &PositionMap,
    ) -> ValidationReport {
        let _validate = timings::stage(ValidationStage::Validate);
        let templates = simplified_schema::coerce::NestedTemplates::default();
        let candidate = self.complete(std::borrow::Cow::Borrowed(frontmatter), &templates);
        self.validate_instance(
            candidate,
            frontmatter,
            frontmatter,
            &ProblemPositions::Built(positions),
            &templates,
            bound_operands::FlagOrigin::Input,
        )
    }

    /// The nested templates of `authored` that this schema marks `deferred`
    /// ([`coerce::nested_templates`]).
    fn nested_templates(&self, authored: &Value) -> simplified_schema::coerce::NestedTemplates {
        coerce::nested_templates(self.conversion(), &self.json_schema, authored)
    }

    /// `instance` with each eager `file` leaf at or below one of `defaults`
    /// (a filled default's path in `instance` and the schema file that
    /// declared it) replaced by the absolute path of the entry it selects
    /// from that file's folder, the entry composition binds it to. Every
    /// arm, file check, and `match()` then judges that entry, never the
    /// default's text looked up from the document. A leaf no selected eager
    /// `file` alternative reaches ([`rewrite::retain_selected_defaults`])
    /// keeps its text and stays a string.
    ///
    /// A leaf whose text selects no regular file from that folder (nothing
    /// there, or a directory) keeps its text too, but is still judged from
    /// the declaring file: its eager `file` check fails there, so the
    /// verdict reports it at its default, and a same-named file beside the
    /// document never stands in for it. A string alternative judges the
    /// text as written. A template or a URL is not a local selection and is
    /// judged as any value is.
    ///
    /// ## Returns
    ///
    /// Each replaced or failed leaf's JSON Pointer with the declaring
    /// file's context, for a [`validate::CallerOrigins::judging`] scope over
    /// `instance` that judges its file check and `match()` from there.
    pub(crate) fn select_default_files(
        &self,
        instance: &mut Value,
        defaults: &[(Vec<crate::markdown::compose::ValuePathSegment>, PathBuf)],
    ) -> Vec<(String, biscuit_file::FileResolutionContext)> {
        let mut selected = Vec::new();
        let mut failed: Vec<(String, biscuit_file::FileResolutionContext)> = Vec::new();
        for (at, declared) in defaults {
            let context = self.file_resolution_context.for_source(declared);
            for leaf in rewrite::eager_leaves_below(&self.json_schema, instance, at) {
                let pointer = crate::markdown::compose::file_values::pointer_of(&leaf);
                if selected.iter().any(|written: &rewrite::SelectedDefault| written.path == leaf)
                    || failed.iter().any(|(held, _)| *held == pointer)
                {
                    continue;
                }
                let Some(slot) = instance.pointer_mut(&pointer) else {
                    continue;
                };
                match slot.as_str().map(|raw| default_file_operand(raw, &context)) {
                    Some(DefaultFile::Selected(entry)) => {
                        let original = std::mem::replace(slot, Value::String(entry));
                        selected.push(rewrite::SelectedDefault { path: leaf, original, context: context.clone() });
                    }
                    Some(DefaultFile::Unselected) => failed.push((pointer, context.clone())),
                    Some(DefaultFile::NotLocal) | None => {}
                }
            }
        }
        rewrite::retain_selected_defaults(self, instance, self.base_dir.as_deref(), &mut selected);
        selected
            .into_iter()
            .map(|leaf| (crate::markdown::compose::file_values::pointer_of(&leaf.path), leaf.context))
            .chain(failed)
            .collect()
    }

    /// Each of `defaults` a schema file declared, as the path it filled in
    /// `instance` and that file.
    fn declared_default_files(
        &self,
        instance: &Value,
        defaults: &[AppliedDefault],
    ) -> Vec<(Vec<crate::markdown::compose::ValuePathSegment>, PathBuf)> {
        use crate::markdown::compose::ValuePathSegment;
        defaults
            .iter()
            .filter_map(|default| {
                let Some(simplified_schema::SchemaSourceId::File(declared)) = default.origin.as_ref()?.source.as_ref() else {
                    return None;
                };
                let mut node = instance;
                let mut at = Vec::new();
                for segment in default.path.segments() {
                    let step = match node {
                        Value::Array(_) => ValuePathSegment::Index(segment.parse().ok()?),
                        _ => ValuePathSegment::Key(segment.clone()),
                    };
                    node = match &step {
                        ValuePathSegment::Key(key) => node.get(key)?,
                        ValuePathSegment::Index(index) => node.get(index)?,
                    };
                    at.push(step);
                }
                Some((at, declared.clone()))
            })
            .collect()
    }

    /// Shared validation body over an already-prepared candidate. Callers
    /// choose the preparation: [`Self::validate_with_positions`] passes a
    /// coerced working copy, the `validate_raw` pair passes the instance as
    /// parsed; either holds the defaults its preparation applied, which the
    /// report lists. A candidate the default engine refused is
    /// reported as one problem at the schema default. Problems owed to one
    /// of `templates` are left out as they are collected.
    ///
    /// Every value the schema types as a generated lifecycle verb's operands
    /// is bound through that verb's runtime registration, whose verdict
    /// decides its literal operands ([`bound_operands`]): the operands of an
    /// accepted call are set aside like templates, and a rejected call is a
    /// problem even where the types alone accept it. Calls are bound from
    /// `authored`, the instance before conversion, since a registration
    /// judges the value as written (`length` refuses `true`, which the
    /// working copy holds as `"true"`). A malformed template in an operand
    /// is a syntax problem whatever its type accepts; operands are scanned
    /// for one in `stored`, `authored` as loaded with its literal tokens
    /// still encoded.
    ///
    /// Every lifecycle action dictionary is judged by the lifecycle parser's
    /// placement and branch-shape rules, its `no_error` flags counted only
    /// where `origin` shows them authored.
    ///
    /// Problems are located with `positions` once the report is settled, so a
    /// valid instance never asks for a position map.
    fn validate_instance(
        &self,
        candidate: Result<simplified_schema::DefaultPreparation<'_>, SchemaError>,
        authored: &Value,
        stored: &Value,
        positions: &ProblemPositions<'_>,
        templates: &simplified_schema::coerce::NestedTemplates,
        origin: bound_operands::FlagOrigin<'_>,
    ) -> ValidationReport {
        let simplified_schema::DefaultPreparation { candidate, defaults } = match candidate {
            Ok(prepared) => prepared,
            // No authored text holds the default, so the problem is never
            // located: it names the property and the schema location.
            Err(error) => {
                let problems = vec![default_problem(&error)];
                return ValidationReport {
                    valid: false,
                    problems,
                    pending: Vec::new(),
                    deferred: templates.pointers(),
                    advisories: self.advisories.clone(),
                    trigger_findings: Vec::new(),
                    defaults: Vec::new(),
                    key_advice: Vec::new(),
                };
            }
        };
        // A default a schema file declared is judged as the file it selects
        // from that file's folder, as composition binds it.
        let declared = self.declared_default_files(candidate.as_ref(), &defaults);
        let mut judged = None;
        let mut default_origins = validate::CallerOrigins::default();
        if !declared.is_empty() {
            let mut selected = candidate.as_ref().clone();
            let occurrences = self.select_default_files(&mut selected, &declared);
            if !occurrences.is_empty() {
                default_origins = default_origins.with_supplied_occurrences(occurrences);
                judged = Some(selected);
            }
        }
        let instance = judged.as_ref().unwrap_or(candidate.as_ref());
        let bound = self
            .conversion()
            .marks_operands(&self.json_schema)
            .then(|| bound_operands::BoundOperands::bind(&self.json_schema, authored, stored, origin));
        let widened;
        let templates = match &bound {
            Some(bound) if !bound.settled.is_empty() => {
                widened = templates.with_settled(&bound.settled);
                &widened
            }
            _ => templates,
        };
        let failures = std::cell::OnceCell::new();
        let excused = |problem: &ValidationProblem| {
            templates.excuses_problem(problem, self.conversion(), &self.json_schema, instance, &failures)
        };
        let anchors = validate::FileRefAnchors::Resolved {
            base_dir: self.base_dir.as_deref(),
            fallback: self.file_ref_fallback_dir.as_deref(),
            context: &self.file_resolution_context,
            excused: (!templates.is_empty()).then_some(&excused as &validate::Excused<'_>),
        };
        // Each value a caller supplied below a property is judged in its own
        // origin, as an occurrence of this instance.
        let mut problems =
            default_origins.judging(instance, || {
                self.caller_origins.judging(instance, || self.validators.collect_problems(&self.json_schema, instance, anchors))
            });
        simplified_schema::coerce::annotate_problems(self.conversion(), &self.json_schema, instance, templates, &mut problems);
        simplified_schema::prepared::describe_problems_with_authored(&self.json_schema, instance, authored, &mut problems);
        // After the enrichment: a binder's problem names its call, and the
        // description found at its place would be an arbitrary arm's.
        if let Some(bound) = &bound {
            bound.report_malformed(&mut problems);
            bound.report_refused_targets(&mut problems);
            bound.report_refused_scalars(&mut problems);
            bound.report_rejections(&mut problems);
            bound.report_placements(&mut problems);
        }
        positions.locate_all(&mut problems);
        // After locating: a problem with an inserted value belongs to its
        // default, and an ancestor's position would invent an authored one.
        simplified_schema::defaults::attribute_problems(&mut problems, &simplified_schema::defaults::filling_missing(&defaults, authored));
        let mut key_advice = validate::key_advice(&self.json_schema, authored);
        positions.locate_all(&mut key_advice);
        ValidationReport {
            valid: problems.is_empty(),
            problems,
            pending: Vec::new(),
            deferred: templates.pointers(),
            advisories: self.advisories.clone(),
            trigger_findings: Vec::new(),
            defaults,
            key_advice,
        }
    }

    /// Validates like [`Self::validate_with_positions`], then applies the
    /// compose-parity deferral rules from `options` as data (R-5 Priority 3).
    ///
    /// Top-level values that are a whole-value `$(...)` shell expression or
    /// still hold an unresolved `{{ ... }}` template are collected into
    /// [`ValidationReport::pending`]. With [`PendingPolicy::Defer`] (the
    /// default), a problem is dropped when its key is a whole-value `$(...)`
    /// or when the authored value at the problem's own path holds a
    /// `{{ ... }}` template — mirroring compose's pre-shell gate, which lets
    /// a later pass re-validate the rendered value. A problem on a literal
    /// sibling of a template stays, and so does one on a malformed template
    /// (`{{ 1 + }}`), which no rendering can settle. Independently of the policy, templates at
    /// places the schema marks `deferred` are never judged. Keys in
    /// `options.excluded_keys` have their problems dropped unconditionally
    /// (caller-owned keys).
    ///
    /// Nothing here executes a shell command, reads the environment, or
    /// touches the network: pending values are recognised lexically only.
    pub fn validate_with_options(
        &self,
        frontmatter: &Value,
        positions: &PositionMap,
        options: &ValidationOptions,
    ) -> ValidationReport {
        let mut report = self.judge_stored(frontmatter, &ProblemPositions::Built(positions), false);
        let pending = scan_pending_values(frontmatter);
        let defer = matches!(options.pending_policy, PendingPolicy::Defer);

        let deferred = &report.deferred;
        report.problems.retain(|problem| {
            let Some(key) = attributable_top_level_key(problem) else {
                return true;
            };
            if options.excluded_keys.contains(&key) {
                return false;
            }
            !defer || !pending_rendering_sets_aside(problem, &key, frontmatter, deferred)
        });
        report.defaults.retain(|applied| !applied.path.segments().first().is_some_and(|key| options.excluded_keys.contains(key)));
        report.valid = report.problems.is_empty();
        report.pending = pending;
        report
    }

    /// Returns the compiled validator of an object schema; `None` for a root
    /// union, which is judged arm by arm. Mainly for advanced callers; the
    /// `validate` method is the normal entry point.
    pub fn validator(&self) -> Option<&Validator> {
        match &self.validators {
            CompiledValidators::Object(validator) => Some(validator),
            CompiledValidators::RootUnion(_) => None,
        }
    }

    /// Normalizes eager-`file`-typed frontmatter values to portable text.
    ///
    /// Walks the compiled schema for every present, non-null value under an
    /// eager `format: darkmatter-file` marker, resolves it from the document,
    /// and rewrites it to the same projection `relative(value)` /
    /// `dirname(value)` produce, using the request-scoped resolution context
    /// this schema was built with. Pure: the caller's `frontmatter` is never
    /// mutated.
    ///
    /// The result is text only. Composition binds each eager value to the
    /// file it selected and spells it from the launch checkout; this method
    /// keeps no such identity and spells differently in one case:
    ///
    /// - inside the context's repository the text is checkout-relative
    ///   (`sub/mod.md`), the spelling composition shows;
    /// - outside it, the text is relative to the document's directory or the
    ///   home (`~/…`), where composition shows the absolute path.
    ///
    /// Read back, the text is resolved again from the document, not from the
    /// file it named; a checkout-relative text a document-relative file
    /// shadows names that other file. Use the composed report's
    /// `file_values` when the selected file matters.
    ///
    /// ## Precondition
    ///
    /// The caller MUST have validated `frontmatter` against this schema
    /// already (compose does so on its accepted effective schema). This method
    /// does not validate; it assumes every present eager-`file` value already
    /// resolves to an existing local file. Rewriting an unvalidated instance
    /// is harmless (the rewrite leaves unresolvable values verbatim) but the
    /// caller is responsible for gating it behind a successful validation.
    ///
    /// ## Composition-pending keys
    ///
    /// Top-level keys still holding a `$(...)` shell expression or unresolved
    /// `{{ ... }}` template (compose pre-shell stage) are skipped verbatim —
    /// they are re-resolved at post-shell re-validation. Pass the same
    /// `composition_pending` set [`simplified_schema::coerce::coerce_frontmatter_with_pending`]
    /// consumes.
    ///
    /// ## Examples
    ///
    /// A raw caller-supplied reference under an eager `file(eager)` property is
    /// rewritten to the portable text of the file it resolves to:
    ///
    /// ```no_run
    /// use std::collections::HashSet;
    ///
    /// use darkmatter::markdown::Markdown;
    /// use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context};
    /// use darkmatter::markdown::schemas::DarkmatterSchemas;
    ///
    /// // `area/prompt.md` declares `$schema: { spec: file(eager; required) }`
    /// // and the repo root sits above `area/`. The schema resolves document-
    /// // first against the prompt's directory.
    /// let path = std::path::Path::new("area/prompt.md");
    /// let md = Markdown::try_from(path).unwrap();
    /// let snapshot = RequestSnapshot::new(std::env::current_dir().unwrap());
    /// let context = build_resolution_context(&snapshot).unwrap();
    /// let effective = DarkmatterSchemas::new(context)
    ///     .effective_for(&md)
    ///     .unwrap()
    ///     .unwrap();
    ///
    /// let input = serde_json::json!({ "spec": "./spec.md" });
    /// let outcome = effective.normalize_frontmatter(&input, &HashSet::new());
    /// // Raw `./spec.md` -> checkout-relative `area/spec.md`.
    /// assert_eq!(outcome.value["spec"], serde_json::json!("area/spec.md"));
    /// // The caller's input is never mutated.
    /// assert_eq!(input["spec"], serde_json::json!("./spec.md"));
    /// ```
    ///
    /// ## Returns
    ///
    /// A [`NormalizationOutcome`] carrying the rewritten instance plus a flag
    /// telling the caller whether any eager-`file` value actually changed.
    /// The caller's `frontmatter` argument is never mutated.
    pub fn normalize_frontmatter(
        &self,
        frontmatter: &Value,
        composition_pending: &HashSet<String>,
    ) -> NormalizationOutcome {
        let Some(base_dir) = self.base_dir.as_deref() else {
            // No document anchor was threaded (only possible outside the
            // production `effective_for` path, which always sets `base_dir`).
            // Without an anchor the projection is undefined; leave the instance
            // verbatim rather than introducing an ambient-CWD anchor (spec:
            // "Implementation constraints").
            return NormalizationOutcome {
                value: frontmatter.clone(),
                changed: false,
            };
        };
        rewrite::rewrite_for_effective(self, frontmatter, base_dir, composition_pending)
    }

    /// The document directory this schema's eager `file` values resolve
    /// from; `None` when no document anchor was threaded.
    pub(crate) fn document_base_dir(&self) -> Option<PathBuf> {
        self.base_dir.clone()
    }
}

/// Outcome of validating a document's frontmatter against its effective
/// schema.
#[derive(Debug, Clone)]
pub struct ValidationReport {
    /// `true` when no problems were found.
    pub valid: bool,
    /// Individual problems, in `iter_errors` order.
    pub problems: Vec<ValidationProblem>,
    /// Top-level values that could not be validated yet, wholly or in part,
    /// because they still hold a `$(...)` shell expression or an unresolved
    /// `{{ ... }}` template (R-5 Priority 3). A list or mapping holding a
    /// template is listed even though at most its templates at places the
    /// schema marks `deferred` are deferred.
    /// Always empty for [`EffectiveSchema::validate`] /
    /// [`EffectiveSchema::validate_with_positions`]; populated only by
    /// [`EffectiveSchema::validate_with_options`], which mirrors the compose
    /// deferral rules without executing anything.
    pub pending: Vec<PendingValue>,
    /// JSON Pointers of the `{{ ... }}` templates this validation accepted
    /// without judging because the schema marks their place `deferred`. A
    /// caller that sets problems aside for later rendering consults it (see
    /// [`awaits_rendering`]): a problem left beside an accepted template is
    /// genuine, since that template's value was already allowed for.
    pub deferred: Vec<String>,
    /// Non-fatal findings discovered while resolving the effective schema.
    pub advisories: Vec<SchemaAdvisory>,
    /// The schema triggers automatic discovery skipped as invalid, in
    /// discovery order. Filled by [`DarkmatterSchemas::validate`] and
    /// [`DarkmatterSchemas::validate_for_phase`] whether or not an effective
    /// schema exists; empty from an [`EffectiveSchema`]'s own validation.
    pub trigger_findings: Vec<library_triggers::InvalidTriggerFinding>,
    /// The defaults default preparation applied to missing or `null`
    /// properties, required or not, in walk order (parents before children,
    /// declaration order, ascending array index). Empty when no default
    /// applies. Validation never inserts them into the caller's value;
    /// composition writes them into the composed frontmatter.
    pub defaults: Vec<AppliedDefault>,
    /// Near-miss key advice ([`ValidationProblemCode::NearMissKey`]): an
    /// undeclared key of an object whose schema opts in with
    /// `$advise-unknown-keys` that closely resembles exactly one declared
    /// key. Advice never makes the report invalid; located like a problem.
    pub key_advice: Vec<ValidationProblem>,
}

/// An agent prompt's launch view of its frontmatter
/// ([`EffectiveSchema::prompt_launch_instance`]).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PromptLaunchInstance {
    /// The value the launch verdict judges: the instance without its
    /// placeholders. Defaults are not applied to it; the verdict applies them.
    pub candidate: Value,
    /// The top-level keys whose document-authored `null` stands for a value
    /// a later actor supplies.
    pub placeholders: BTreeSet<String>,
}

/// An agent prompt's launch verdict
/// ([`EffectiveSchema::validate_prompt_launch`]).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct PromptLaunchReport {
    /// The verdict on the launch candidate. A placeholder for a
    /// `required; eager` property is a root
    /// [`ValidationProblemCode::MissingRequired`] problem naming it.
    pub report: ValidationReport,
    /// The placeholders the verdict treated as absent.
    pub placeholders: BTreeSet<String>,
}

/// `value` without the top-level `keys`; a value that is not a mapping is
/// returned as it is.
fn without_keys(value: &Value, keys: &BTreeSet<String>) -> Value {
    match value {
        Value::Object(map) if !keys.is_empty() => {
            Value::Object(map.iter().filter(|(key, _)| !keys.contains(*key)).map(|(k, v)| (k.clone(), v.clone())).collect())
        }
        _ => value.clone(),
    }
}

/// What preparing a document's effective schema found, returned beside the
/// [`ValidationReport`] the same preparation produced (see
/// [`DarkmatterSchemas::validate_summarized`]).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PreparationSummary {
    /// The layers that applied; empty when no schema did.
    pub layers: SchemaLayers,
    /// The files the schema was prepared from, as
    /// [`EffectiveSchema::dependencies`] lists them; empty when no schema
    /// applied.
    pub dependencies: Vec<PathBuf>,
}

impl PreparationSummary {
    /// Whether any schema layer applied. When `false` the report is vacuously
    /// valid.
    #[must_use]
    pub fn has_schema(&self) -> bool {
        !self.layers.is_empty()
    }
}

/// The layers merged into an [`EffectiveSchema`], so a caller can say which
/// schema judged a document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SchemaLayers {
    /// The document's own schema applied: its `$schema` (an inline mapping,
    /// a file reference or bare name, or a root union), or a YAML document's
    /// claimed definition.
    pub document: bool,
    /// The matching triggers that layered a payload, in layering order:
    /// additive registered triggers first (see [`Self::additive`]), then
    /// the selected registered host's (see [`Self::registered`]), then the
    /// schema roots'. A matcher-only trigger layers nothing and is absent.
    pub triggers: Vec<TriggerSource>,
    /// The configured baseline applied.
    pub baseline: bool,
    /// The registered host whose triggers layered, when one did.
    pub registered: Option<RegisteredLayers>,
    /// How many of the first [`Self::triggers`] are additive registered
    /// triggers (`registration-mode: additive`), which layer below the
    /// selected host's, whichever host that is.
    pub additive: usize,
    /// How many of the [`additive`](Self::additive) layers are templates
    /// this pass could not resolve (no session, a pins-only pass without a
    /// pin, a read nobody granted), layered with no suggestions. An editor
    /// resolves them in the background and serves the result next.
    pub withheld: usize,
}

/// [`DarkmatterSchemas::registered_trace`]'s result.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RegisteredTrace {
    /// The host, and the triggers that layer.
    pub origin: RegisteredLayers,
    /// Every one of the host's triggers, in manifest order.
    pub triggers: Vec<library_triggers::TriggerTraceEntry>,
    /// The `dm.host.trigger_conflict` the matched concrete payloads meet,
    /// which every preparing consumer refuses the document with.
    pub conflict: Option<simplified_schema::HostTriggerConflict>,
}

/// Where a registered host's layers came from, for inspection output.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RegisteredLayers {
    /// The manifest's `host`.
    pub host: String,
    /// The manifest's `version`.
    pub version: String,
    /// The manifest file.
    pub manifest: PathBuf,
    /// The profile's content revision
    /// ([`RegisteredHostProfile::revision`](crate::config::registration::RegisteredHostProfile::revision)).
    pub revision: String,
    /// The host's trigger files that layered, in manifest order: the
    /// entries of [`SchemaLayers::triggers`] after the
    /// [`additive`](SchemaLayers::additive) ones.
    pub triggers: Vec<PathBuf>,
}

impl RegisteredLayers {
    /// The registered origin of `profile`, with no trigger yet.
    #[must_use]
    pub fn of(profile: &crate::config::registration::RegisteredHostProfile) -> Self {
        Self {
            host: profile.host().to_string(),
            version: profile.version().to_string(),
            manifest: profile.manifest().path.clone(),
            revision: profile.revision().to_string(),
            triggers: Vec::new(),
        }
    }
}

impl SchemaLayers {
    /// Whether no layer applied.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.document && self.triggers.is_empty() && !self.baseline
    }
}

impl ValidationReport {
    /// The valid report of a document no schema applies to.
    fn vacuous() -> Self {
        Self {
            key_advice: Vec::new(),
            valid: true,
            problems: Vec::new(),
            pending: Vec::new(),
            deferred: Vec::new(),
            advisories: Vec::new(),
            trigger_findings: Vec::new(),
            defaults: Vec::new(),
        }
    }
}

/// Takes the default at `segments` out of `copy`: back to `null` where the
/// input wrote `null` (`written`), removed where the input had no key.
fn withdraw_default(copy: &mut Value, segments: &[String], written: bool) {
    let Some((last, parents)) = segments.split_last() else {
        return;
    };
    let holder = parents.iter().try_fold(copy, |holder, segment| match holder {
        Value::Object(map) => map.get_mut(segment),
        Value::Array(items) => segment.parse::<usize>().ok().and_then(|index| items.get_mut(index)),
        _ => None,
    });
    if let Some(Value::Object(map)) = holder {
        if written {
            if let Some(slot) = map.get_mut(last) {
                *slot = Value::Null;
            }
        } else {
            map.shift_remove(last);
        }
    }
}

/// What a default's text selects from its declaring file's context
/// ([`default_file_operand`]).
enum DefaultFile {
    /// The absolute path of the existing regular file it selects.
    Selected(String),
    /// A local reference that selects no regular file there: nothing at
    /// its target, a directory, or a resolution failure.
    Unselected,
    /// A template, a URL, or text that is no file reference: not a local
    /// selection at all.
    NotLocal,
}

/// What a default's `raw` text selects from `context`, its declaring file's.
fn default_file_operand(raw: &str, context: &biscuit_file::FileResolutionContext) -> DefaultFile {
    if crate::markdown::literal_token::holds_pending_syntax(raw) {
        return DefaultFile::NotLocal;
    }
    let normalized = crate::markdown::compose::expression::resolve_ctx::normalize_path_arg(raw);
    let Ok(reference) = biscuit_file::FileReference::new(&normalized) else {
        return DefaultFile::NotLocal;
    };
    if reference.class().kind == biscuit_file::FileReferenceKind::Url {
        return DefaultFile::NotLocal;
    }
    match reference.resolve_detailed(context).selected_local_target() {
        Some(target) => DefaultFile::Selected(
            biscuit_file::faithful_path_text(target.path()).unwrap_or_else(|| target.path().to_string_lossy().into_owned()),
        ),
        None => DefaultFile::Unselected,
    }
}

/// The problem a default the engine refused becomes: at the property the
/// default stands in for (the document root when the error names none),
/// with the default's JSON Pointer in the lowered schema as its
/// `schema_path`, and no line or column, since no authored text holds it.
fn default_problem(error: &SchemaError) -> ValidationProblem {
    let (property, schema_pointer) = match error {
        SchemaError::InvalidDefault { path, pointer, .. } => (Some(&**path), Some(pointer.as_str())),
        SchemaError::ConflictingDefaults { pointer, .. } => (None, Some(pointer.as_str())),
        SchemaError::RecursiveDefault { path, .. } => (path.as_ref(), None),
        _ => (None, None),
    };
    let pointer: String = property
        .map(|path| {
            path.segments()
                .iter()
                .map(|segment| format!("/{}", segment.replace('~', "~0").replace('/', "~1")))
                .collect()
        })
        .unwrap_or_default();
    ValidationProblem {
        validator_words_end: None,
        supplier: None,
        hint: None,
        instance_path: JsonPointer::parse(&pointer),
        path: pointer,
        message: error.to_string(),
        kind: ValidationProblemKind::Invalid,
        property: property.and_then(|path| path.segments().last().cloned()),
        line: None,
        column: None,
        arm_index: None,
        description: None,
        code: ValidationProblemCode::ConstraintViolation,
        schema_path: schema_pointer.map(JsonPointer::parse),
        offending_property: None,
        offending_properties: Vec::new(),
        file_reference: None,
        caller_file: None,
        evidence: Some(simplified_schema::ValidationEvidence::DefaultPreparationFailed),
        default: None,
    }
}

/// Code of the warning for a schema trigger automatic discovery skipped
/// because its envelope or payload failed to load.
pub use simplified_schema::triggers::SCHEMA_INVALID_TRIGGER_CODE;
/// A top-level frontmatter value that cannot be validated yet because it holds
/// a deferred composition construct (R-5 Priority 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingValue {
    /// The top-level frontmatter key.
    pub key: String,
    /// JSON Pointer to the pending value (`/{key}`).
    pub path: JsonPointer,
    /// Why the value is pending.
    pub reason: PendingValueReason,
}

/// Why a [`PendingValue`] is deferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingValueReason {
    /// The value is a whole-value `$(...)` shell expression that has not run.
    ShellExpression,
    /// The value holds an unresolved `{{ ... }}` template.
    UnresolvedTemplate,
}

/// How [`EffectiveSchema::validate_with_options`] treats pending values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingPolicy {
    /// Drop a problem whose key is a whole-value `$(...)`, or whose own
    /// path holds an unresolved `{{ ... }}` template (mirrors compose when a
    /// later pass will re-validate the rendered value).
    Defer,
    /// Keep every problem; pending values are still listed on
    /// [`ValidationReport::pending`] but do not suppress diagnostics.
    Report,
}

/// Options controlling [`EffectiveSchema::validate_with_options`] (R-5
/// Priority 3). Mirrors the compose deferral rules without executing anything.
#[derive(Debug, Clone)]
pub struct ValidationOptions {
    /// How to treat top-level values still holding `$(...)` / `{{ ... }}`.
    pub pending_policy: PendingPolicy,
    /// Top-level keys whose problems are dropped entirely (caller-owned keys,
    /// mirroring compose's `exclude_keys`).
    pub excluded_keys: HashSet<String>,
}

impl Default for ValidationOptions {
    fn default() -> Self {
        Self {
            pending_policy: PendingPolicy::Defer,
            excluded_keys: HashSet::new(),
        }
    }
}


struct Derivation {
    merged: Arc<Value>,
    merged_digest: SchemaDigest,
    phase: SchemaPhase,
    derived: Arc<Value>,
    derived_digest: SchemaDigest,
}
const RECENT_DERIVATIONS: usize = 8;
/// [`passive_derivation`]'s memo; module-level so [`reset_process_caches_for_bench`] can clear it.
static DERIVATIONS: std::sync::Mutex<Vec<Derivation>> = std::sync::Mutex::new(Vec::new());

struct LayerProjection {
    layer: Arc<Value>,
    digest: SchemaDigest,
    phase: SchemaPhase,
    projected: Arc<Value>,
    projected_digest: SchemaDigest,
}
const RECENT_LAYER_PROJECTIONS: usize = 16;
/// [`project_layer`]'s memo; module-level so [`reset_process_caches_for_bench`] can clear it.
static LAYER_PROJECTIONS: std::sync::Mutex<Vec<LayerProjection>> = std::sync::Mutex::new(Vec::new());

/// `layer` with `phase`'s presence rules: its SimplifiedSchema declarations
/// lowered at `phase` and overlaid on its resolved JSON
/// ([`phase::merge_with_effective`]), identified as the layer's identity
/// derived through the projection and the projected schema's canonical
/// digest. A raw layer keeps its authored constraints and its identity.
///
/// Memoized for the process over recent projections, matched by `Arc`
/// identity for the layer's JSON (which an entry holds alive) and by its
/// digest. A baseline or payload is shared across documents, and its
/// SimplifiedSchema declarations travel with that JSON.
fn project_layer(layer: &PhaseLayer, phase: SchemaPhase) -> Result<PhaseLayer, SchemaError> {
    if matches!(layer.source, PhaseSource::Raw) {
        return Ok(layer.clone());
    }
    let same = |entry: &LayerProjection| {
        Arc::ptr_eq(&entry.layer, &layer.json) && entry.digest == layer.digest && entry.phase == phase
    };
    let projected = |json: &Arc<Value>, digest: SchemaDigest| PhaseLayer {
        json: Arc::clone(json),
        digest,
        source: layer.source.clone(),
    };
    {
        let mut entries = LAYER_PROJECTIONS.lock().expect("layer projection memo poisoned");
        if let Some(index) = entries.iter().position(same) {
            let hit = entries.remove(index);
            let result = projected(&hit.projected, hit.projected_digest);
            entries.push(hit);
            return Ok(result);
        }
    }

    let Some(lowered) = layer.source.lower(phase)? else {
        return Ok(layer.clone());
    };
    let merged = phase::merge_with_effective(&layer.json, lowered)?;
    let (json, digest) = if merged == *layer.json {
        (Arc::clone(&layer.json), layer.digest)
    } else {
        let digest = LayeredIdentity::derived_from(layer.digest)
            .phase_projection(phase, Some(SchemaDigest::canonical(&merged)))
            .finish();
        (Arc::new(merged), digest)
    };

    let mut entries = LAYER_PROJECTIONS.lock().expect("layer projection memo poisoned");
    if entries.len() == RECENT_LAYER_PROJECTIONS {
        entries.remove(0);
    }
    entries.push(LayerProjection {
        layer: Arc::clone(&layer.json),
        digest: layer.digest,
        phase,
        projected: Arc::clone(&json),
        projected_digest: digest,
    });
    Ok(projected(&json, digest))
}

/// `effective`, assembled from `layers`, judged at `phase`: every
/// SimplifiedSchema layer projected to the phase ([`project_layer`]; the
/// document's projection is `projected_document`), merged again in the
/// order and root-union pairing that built `effective`
/// ([`assemble_layers`]), and made passive unless `files` keeps the eager
/// file checks; with the identity of the result.
///
/// A result identified as `effective` is `effective` itself, with its
/// identity `effective_digest`. Otherwise the identity is the layered
/// identity of the projected layers (each changed layer's derived through
/// its projection), derived again through the passive step when it changed
/// anything. A passive candidate and a canonical one therefore share a
/// compiled validator only when their schemas are equal.
///
/// Every step is memoized for the process: a layer's projection, the merge
/// ([`merged_trigger_schema`]), and the passive copy
/// ([`passive_derivation`]). A run judges the same schema at a phase several
/// times, and the shared result lets the validator cache reuse one compiled
/// validator for it.
fn phase_json_schema(
    effective: &Arc<Value>,
    effective_digest: Option<SchemaDigest>,
    layers: &PhaseLayers,
    projected_document: Option<Value>,
    phase: SchemaPhase,
    files: FileChecks,
) -> Result<(Arc<Value>, Option<SchemaDigest>), SchemaError> {
    let baseline = layers.baseline.as_ref().map(|layer| project_layer(layer, phase)).transpose()?;
    let triggers = layers.triggers.iter().map(|layer| project_layer(layer, phase)).collect::<Result<Vec<_>, _>>()?;
    let Some((merged, merged_digest)) =
        assemble_layers(baseline.as_ref().map(|layer| (&layer.json, layer.digest)), &triggers, projected_document)?
    else {
        return Ok((Arc::clone(effective), effective_digest));
    };

    let (derived, derived_digest) = match files {
        FileChecks::Passive => passive_derivation(merged, merged_digest, phase),
        FileChecks::Canonical => (merged, merged_digest),
    };
    // Nothing to project and no eager file to make passive: the phase judges
    // the effective schema itself, and shares its compiled validator.
    if Arc::ptr_eq(&derived, effective) || effective_digest == Some(derived_digest) {
        return Ok((Arc::clone(effective), effective_digest));
    }
    Ok((derived, Some(derived_digest)))
}

/// How [`DarkmatterSchemas::validate_located`] judges a document.
#[derive(Clone, Copy)]
enum Judgment<'k> {
    /// The unphased authoring contract.
    Unphased,
    /// A runtime phase, with passive file checks.
    Phase(SchemaPhase),
    /// An agent prompt's launch verdict, the named keys being the document's
    /// own ([`EffectiveSchema::judge_prompt_launch`]).
    PromptLaunch(&'k BTreeSet<String>),
}

/// Whether a phase candidate probes the filesystem for eager `file` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileChecks {
    /// Every eager `file` value is judged as a reference only
    /// ([`phase::make_passive`]): analysis and completion candidates.
    Passive,
    /// An eager `file` value must name an existing file, as in the unphased
    /// schema: the canonical prompt launch candidate.
    Canonical,
}

/// `merged` made passive ([`phase::make_passive`]) with its identity:
/// `merged` itself when nothing changed, otherwise `merged_digest` derived
/// through the passive step.
///
/// Memoized for the process over a few recent merges, matched by `Arc`
/// identity (which an entry holds alive) and digest: the step walks the
/// whole merged schema, and copies it when it names an eager file.
fn passive_derivation(merged: Arc<Value>, merged_digest: SchemaDigest, phase: SchemaPhase) -> (Arc<Value>, SchemaDigest) {
    let same = |derivation: &Derivation| {
        Arc::ptr_eq(&derivation.merged, &merged) && derivation.merged_digest == merged_digest && derivation.phase == phase
    };
    {
        let mut derivations = DERIVATIONS.lock().expect("phase schema memo poisoned");
        if let Some(index) = derivations.iter().position(same) {
            let hit = derivations.remove(index);
            let derived = (Arc::clone(&hit.derived), hit.derived_digest);
            derivations.push(hit);
            return derived;
        }
    }

    // Read before copying: most merged schemas name no eager file, and
    // copying and comparing one (hundreds of kilobytes) to learn that
    // dominated the step.
    let (derived, derived_digest) = if names_eager_file(&merged) {
        let mut json_schema = merged.as_ref().clone();
        phase::make_passive(&mut json_schema);
        let digest = LayeredIdentity::derived_from(merged_digest).phase_projection(phase, None).finish();
        (Arc::new(json_schema), digest)
    } else {
        (Arc::clone(&merged), merged_digest)
    };
    let mut derivations = DERIVATIONS.lock().expect("phase schema memo poisoned");
    if derivations.len() == RECENT_DERIVATIONS {
        derivations.remove(0);
    }
    derivations.push(Derivation { merged, merged_digest, phase, derived: Arc::clone(&derived), derived_digest });
    (derived, derived_digest)
}

/// Whether `schema` names the eager file format anywhere, which
/// [`phase::make_passive`] rewrites: otherwise the passive step changes
/// nothing.
fn names_eager_file(schema: &Value) -> bool {
    match schema {
        Value::Object(map) => {
            map.get("format").and_then(Value::as_str) == Some(simplified_schema::format::DARKMATTER_FILE_FORMAT)
                || map.values().any(names_eager_file)
        }
        Value::Array(values) => values.iter().any(names_eager_file),
        _ => false,
    }
}

/// The merge of `baseline`, the trigger `layers` (in order), and the
/// document schema `doc` with its identity; `None` when there is no layer.
/// A lone baseline or trigger layer is shared as it is.
fn assemble_layers(
    baseline: Option<(&Arc<Value>, SchemaDigest)>,
    layers: &[PhaseLayer],
    doc: Option<Value>,
) -> Result<Option<(Arc<Value>, SchemaDigest)>, SchemaError> {
    Ok(Some(match (baseline, layers, doc) {
        (Some((json, digest)), [], None) => {
            (Arc::clone(json), LayeredIdentity::new().layer(LayerRole::Baseline, digest).finish())
        }
        (None, [], None) => return Ok(None),
        (None, [layer], None) => {
            (Arc::clone(&layer.json), LayeredIdentity::new().layer(LayerRole::Trigger, layer.digest).finish())
        }
        (baseline, layers, doc) => merged_trigger_schema(baseline, layers, doc)?,
    }))
}

struct Merge {
    baseline: Option<Arc<Value>>,
    layers: Vec<Arc<Value>>,
    /// The layers' digests: one payload `Arc` can stand under two
    /// identities (a registered layer folds its host's revision in), and a
    /// hit must return the identity asked for.
    layer_digests: Vec<SchemaDigest>,
    doc: Option<Value>,
    merged: Arc<Value>,
    digest: SchemaDigest,
}
const RECENT_MERGES: usize = 8;
/// [`merged_trigger_schema`]'s memo; module-level so [`reset_process_caches_for_bench`] can clear it.
static MERGES: std::sync::Mutex<Vec<Merge>> = std::sync::Mutex::new(Vec::new());

/// The merge of `baseline` (its schema and canonical digest), the trigger
/// `layers` (in order), and the document schema `doc`, highest precedence
/// last; and the merge's [`LayeredIdentity`]: each layer's canonical digest
/// in that order, under its role. The document's digest is the canonical
/// digest of its fully resolved schema (imports, template results), so a
/// changed import or template result is a changed identity.
///
/// This is the library's generic layering,
/// `doc.layer_under([baseline, ...layers])` on
/// [`simplified_schema::SimplifiedSchema`], done here over the already
/// lowered layers with the same merge ([`merge_baseline`](simplified_schema::resolve::merge_baseline)) so a hit can be
/// matched by `Arc` identity and the baseline and payloads are never rebuilt
/// as schema objects per page.
///
/// Memoized for the process over a few recent merges. Trigger payloads are
/// large (a host bundle can resolve to megabytes) and the same document is
/// judged several times per run, so re-merging them would dominate every
/// verdict. An entry holds its inputs alive and is matched by `Arc` identity
/// for the baseline and payloads and by value for the (small) document
/// schema, so a hit is always the merge of equal inputs, and its identity
/// theirs. A document schema with no trigger layer (alone or over the
/// baseline) is memoized here too: each request resolves it to a new value,
/// and a hit shares the result and skips hashing the document again.
fn merged_trigger_schema(
    baseline: Option<(&Arc<Value>, SchemaDigest)>,
    layers: &[PhaseLayer],
    doc: Option<Value>,
) -> Result<(Arc<Value>, SchemaDigest), SchemaError> {
    let same = |merge: &Merge| {
        merge.baseline.as_ref().map(Arc::as_ptr) == baseline.map(|(json, _)| Arc::as_ptr(json))
            && merge.layers.len() == layers.len()
            && merge.layers.iter().zip(layers).all(|(held, layer)| Arc::ptr_eq(held, &layer.json))
            && merge.layer_digests.iter().eq(layers.iter().map(|layer| &layer.digest))
            && merge.doc == doc
    };
    {
        let mut merges = MERGES.lock().expect("trigger merge memo poisoned");
        if let Some(index) = merges.iter().position(same) {
            let hit = merges.remove(index);
            let merged = (Arc::clone(&hit.merged), hit.digest);
            merges.push(hit);
            return Ok(merged);
        }
    }

    let mut identity = LayeredIdentity::new();
    if let Some((_, digest)) = baseline {
        identity = identity.layer(LayerRole::Baseline, digest);
    }
    for layer in layers {
        identity = identity.layer(LayerRole::Trigger, layer.digest);
    }
    if let Some(doc) = &doc {
        identity = identity.layer(LayerRole::Document, SchemaDigest::canonical(doc));
    }
    let digest = identity.finish();

    // A registered host's root union (the top of its checked layer) is
    // merged with everything around it at once.
    if let Some(union) = layers.iter().position(|layer| layer.json.get("anyOf").is_some()) {
        let merged = Arc::new(merge_around_union(baseline.map(|(json, _)| json.as_ref()), layers, union, doc.clone())?);
        return Ok(remember_merge(baseline, layers, doc, merged, digest));
    }

    // The lowest layer is borrowed as the first merge base; each higher one
    // is cloned because a merge consumes it.
    let (lowest, rest): (Option<&Value>, &[PhaseLayer]) = match (baseline, layers.split_first()) {
        (Some((base, _)), _) => (Some(base), layers),
        (None, Some((first, rest))) => (Some(&first.json), rest),
        (None, None) => (None, layers),
    };
    let mut higher = rest.iter().map(|layer| layer.json.as_ref().clone()).chain(doc.clone());
    let merged = match (lowest, higher.next()) {
        (Some(lowest), Some(next)) => {
            let mut acc = simplified_schema::resolve::merge_baseline(lowest, next)?;
            for layer in higher {
                acc = simplified_schema::resolve::merge_baseline(&acc, layer)?;
            }
            Arc::new(acc)
        }
        (None, Some(doc)) => Arc::new(doc),
        (Some(lowest), None) => Arc::new(lowest.clone()),
        (None, None) => unreachable!("the caller merges at least one schema"),
    };
    Ok(remember_merge(baseline, layers, doc, merged, digest))
}

/// Records `merged` in the recent-merge memo and returns it with `digest`.
fn remember_merge(
    baseline: Option<(&Arc<Value>, SchemaDigest)>,
    layers: &[PhaseLayer],
    doc: Option<Value>,
    merged: Arc<Value>,
    digest: SchemaDigest,
) -> (Arc<Value>, SchemaDigest) {
    let mut merges = MERGES.lock().expect("trigger merge memo poisoned");
    if merges.len() == RECENT_MERGES {
        merges.remove(0);
    }
    merges.push(Merge {
        baseline: baseline.map(|(json, _)| Arc::clone(json)),
        layers: layers.iter().map(|layer| Arc::clone(&layer.json)).collect(),
        layer_digests: layers.iter().map(|layer| layer.digest).collect(),
        doc,
        merged: Arc::clone(&merged),
        digest,
    });
    (merged, digest)
}

/// The merge of `baseline`, `layers`, and `doc` when `layers[union]` is a
/// root union (only a registered host's checked layer has one, at its top).
///
/// Precedence is the ordinary one, arm by arm: every arm is the lower
/// layers, then the arm's own declarations, then the higher layers (the
/// layers above the union and the document), so a higher declaration wins
/// per key and a higher root rule (`closed`) holds in every arm. A higher
/// root union (the document's) makes the cross product: one arm per host arm
/// and higher arm, host arms major.
///
/// ## Errors
///
/// A merge error.
fn merge_around_union(
    baseline: Option<&Value>,
    layers: &[PhaseLayer],
    union: usize,
    doc: Option<Value>,
) -> Result<Value, SchemaError> {
    use simplified_schema::resolve::merge_baseline;
    let chain = |lowest: Option<Value>, higher: Vec<Value>| -> Result<Option<Value>, SchemaError> {
        let mut acc = lowest;
        for layer in higher {
            acc = Some(match acc {
                Some(lower) => merge_baseline(&lower, layer)?,
                None => layer,
            });
        }
        Ok(acc)
    };
    let lower = chain(baseline.cloned(), layers[..union].iter().map(|layer| layer.json.as_ref().clone()).collect())?;
    let higher = chain(None, layers[union + 1..].iter().map(|layer| layer.json.as_ref().clone()).chain(doc).collect())?;
    let top = layers[union].json.as_ref().clone();
    let with_lower = match lower {
        Some(lower) => merge_baseline(&lower, top)?,
        None => top,
    };
    match higher {
        Some(higher) => merge_over_union_arms(with_lower, &higher),
        None => Ok(with_lower),
    }
}

/// `higher` merged over each arm of the root union `union`, as
/// [`merge_baseline`](simplified_schema::resolve::merge_baseline) merges a
/// document over a simple object: each arm, with the union's root `$defs`,
/// is the lower side, so its definitions keep their meaning and `higher`'s
/// keep their keys. A root-union `higher` yields one arm per pair, the
/// union's arms major; its root annotations replace the union's.
fn merge_over_union_arms(union: Value, higher: &Value) -> Result<Value, SchemaError> {
    let Value::Object(mut root) = union else {
        unreachable!("a lowered root union is an object");
    };
    let Some(Value::Array(arms)) = root.shift_remove("anyOf") else {
        unreachable!("the caller passes a root union");
    };
    let defs = root.shift_remove("$defs");
    let mut merged_arms = Vec::new();
    let mut merged_defs = serde_json::Map::new();
    for arm in arms {
        let mut arm = arm;
        if let (Some(defs), Some(object)) = (&defs, arm.as_object_mut()) {
            object.insert("$defs".into(), defs.clone());
        }
        let Value::Object(mut merged) = simplified_schema::resolve::merge_baseline(&arm, higher.clone())? else {
            unreachable!("a merge yields an object schema");
        };
        if let Some(Value::Object(arm_defs)) = merged.shift_remove("$defs") {
            for (key, body) in arm_defs {
                match merged_defs.get(&key) {
                    Some(held) if *held != body => {
                        return Err(SchemaError::Baseline {
                            message: format!("two arms of the host's root union need different definitions under `$defs/{key}`"),
                            source: None,
                        });
                    }
                    Some(_) => {}
                    None => {
                        merged_defs.insert(key, body);
                    }
                }
            }
        }
        match merged.shift_remove("anyOf") {
            Some(Value::Array(pairs)) => {
                for (key, value) in merged {
                    root.insert(key, value);
                }
                merged_arms.extend(pairs);
            }
            _ => merged_arms.push(Value::Object(merged)),
        }
    }
    root.insert("anyOf".into(), Value::Array(merged_arms));
    if !merged_defs.is_empty() {
        root.insert("$defs".into(), Value::Object(merged_defs));
    }
    Ok(Value::Object(root))
}


/// The top-level frontmatter key a problem is attributable to, mirroring the
/// compose-time deferral rule: the first pointer segment, or the missing
/// property for a missing-required failure on the root itself (its path
/// points at the parent, so a nested one belongs to the key that holds it).
fn attributable_top_level_key(problem: &ValidationProblem) -> Option<String> {
    match problem.instance_path.first() {
        Some(key) => Some(key.to_string()),
        None if problem.code == ValidationProblemCode::MissingRequired => problem.property.clone(),
        None => None,
    }
}

/// Scans a frontmatter instance for top-level values a later compose stage
/// resolves — a whole-value `$(...)` shell expression or a `{{ ... }}`
/// template anywhere in the value — mirroring compose's pre-shell deferral,
/// lexically only, never executing anything. `$(...)` text elsewhere (inside
/// a list, a mapping, or after other text) is never expanded, so it is not
/// pending. `$schema` is skipped (a control key, not data).
fn scan_pending_values(frontmatter: &Value) -> Vec<PendingValue> {
    let Value::Object(map) = frontmatter else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, value) in map {
        if key == "$schema" {
            continue;
        }
        if let Some(reason) = pending_reason(value) {
            out.push(PendingValue {
                key: key.clone(),
                path: JsonPointer::parse(&format!(
                    "/{}",
                    key.replace('~', "~0").replace('/', "~1")
                )),
                reason,
            });
        }
    }
    out
}

/// Classifies a value's deferral reason. A whole-value `$(...)` shell
/// expression takes precedence over a `{{ ... }}` template it contains (the
/// shell value is what a later pass resolves first), matching compose's
/// ordering.
pub(crate) fn pending_reason(value: &Value) -> Option<PendingValueReason> {
    let shell_candidate = value.as_str().is_some_and(|text| {
        crate::markdown::compose::value_origin::authored_shell_candidate(text)
            && crate::markdown::literal_token::holds_pending_syntax(text)
    });
    if shell_candidate {
        Some(PendingValueReason::ShellExpression)
    } else if value_contains_marker(value, "{{") {
        Some(PendingValueReason::UnresolvedTemplate)
    } else {
        None
    }
}

/// Whether the default pending policy ([`PendingPolicy::Defer`]) sets
/// `problem`, on top-level `key` of `frontmatter`, aside as waiting for a
/// later rendering: `key` holds a whole-value `$( … )`, which replaces the
/// whole value, or the value at the problem's own path holds a well-formed
/// `{{ … }}` template the schema did not accept (`deferred`, see
/// [`awaits_rendering`]). Path-precise: rendering a template changes only the
/// value at its own path, so it can settle a problem there or on an ancestor
/// whose subtree holds it, never one on an unrelated sibling.
///
/// `md schema validate` and `md compose`'s verdict on a registered host's
/// event keys (which `md` never renders) share this rule, so both report the
/// same problems.
pub(crate) fn pending_rendering_sets_aside(
    problem: &ValidationProblem,
    key: &str,
    frontmatter: &Value,
    deferred: &[String],
) -> bool {
    if frontmatter.get(key).and_then(pending_reason) == Some(PendingValueReason::ShellExpression) {
        return true;
    }
    // A malformed `{{ … }}` span can never render into a valid value, so its
    // problem stands, as plain validation and Claudine's launch verdict
    // report it.
    let holds = |text: &str| {
        text.contains("{{")
            && crate::markdown::literal_token::holds_pending_syntax(text)
            && !crate::markdown::compose::expression::is_malformed_template(text)
    };
    authored_node_at(frontmatter, &problem.path)
        .is_some_and(|(pointer, node)| awaits_rendering(problem, node, &pointer, deferred, &holds))
}

/// Whether rendering a template could settle `problem`, so a caller that
/// renders later may set it aside: `node` (at `node_pointer`, see
/// [`authored_node_at`]) is a template itself, or a collection holding one,
/// and that template is not one the schema already accepted (`deferred`, from
/// [`ValidationReport::deferred`]). `holds` is the caller's template test.
///
/// Rendering changes values, never keys: an unknown or missing key on a
/// collection is never set aside, and a problem on a literal sibling of a
/// template never reaches a node that holds it.
pub fn awaits_rendering(
    problem: &ValidationProblem,
    node: &Value,
    node_pointer: &str,
    deferred: &[String],
    holds: &dyn Fn(&str) -> bool,
) -> bool {
    fn unaccepted(value: &Value, pointer: &mut String, deferred: &[String], holds: &dyn Fn(&str) -> bool) -> bool {
        match value {
            Value::String(text) => holds(text) && !deferred.iter().any(|accepted| accepted == pointer),
            Value::Array(items) => items.iter().enumerate().any(|(index, item)| {
                let len = pointer.len();
                pointer.push_str(&format!("/{index}"));
                let found = unaccepted(item, pointer, deferred, holds);
                pointer.truncate(len);
                found
            }),
            Value::Object(map) => map.iter().any(|(key, item)| {
                let len = pointer.len();
                pointer.push('/');
                pointer.push_str(&key.replace('~', "~0").replace('/', "~1"));
                let found = unaccepted(item, pointer, deferred, holds);
                pointer.truncate(len);
                found
            }),
            _ => false,
        }
    }
    if !node.is_string()
        && matches!(
            problem.code,
            ValidationProblemCode::UnknownKey | ValidationProblemCode::RemovedKey | ValidationProblemCode::MissingRequired
        )
    {
        return false;
    }
    unaccepted(node, &mut node_pointer.to_string(), deferred, holds)
}

fn value_contains_marker(value: &Value, marker: &str) -> bool {
    match value {
        Value::String(s) => {
            s.contains(marker) && crate::markdown::literal_token::holds_pending_syntax(s)
        }
        Value::Array(items) => items.iter().any(|v| value_contains_marker(v, marker)),
        Value::Object(map) => map.values().any(|v| value_contains_marker(v, marker)),
        _ => false,
    }
}

/// Builds the per-top-level-property origin map for an effective schema.
///
/// Attribution precedence (mirrors the merge order — later layers win):
/// 1. A property present in the resolved **document** schema → document /
///    referenced-file origin.
/// 2. A property present in a **trigger payload** → trigger origin (last
///    trigger in the ordered list wins, since later layers override).
/// 3. Everything else → baseline origin.
///
/// Root-union schemas (no top-level `properties`) yield an empty map — per-arm
/// provenance is not modelled in v1.
fn build_origin_map_with_triggers(
    resolved: Option<&simplified_schema::resolve::ResolvedSchema>,
    trigger_layers: &[TriggerLayer],
    _has_baseline: bool,
    merged: &Value,
) -> SchemaOriginMap {
    let mut out = SchemaOriginMap::new();
    let keys = top_level_keys(merged);
    if keys.is_empty() {
        return out;
    }
    for key in &keys {
        let origin = if resolved.is_some_and(|document| declares_property(&document.json_schema, key)) {
            // Document schema contributed this property.
            resolved
                .map(|r| r.origin.clone())
                .unwrap_or_else(SchemaOrigin::document)
        } else {
            // Check trigger payloads in reverse order — the last trigger that
            // declares the property won the merge slot.
            let from_trigger = trigger_layers
                .iter()
                .rev()
                .find_map(|layer| declares_property(&layer.json_schema, key).then(|| SchemaOrigin::for_trigger(&layer.source)));
            from_trigger.unwrap_or_else(SchemaOrigin::baseline)
        };
        out.insert(key.clone(), origin);
    }
    out
}

/// Whether `schema` declares the top-level property `key`, in its own
/// properties or in a root-union arm's.
/// Removes the value at `path` (keys, and list indices as digits), if any.
fn remove_value_at(value: &mut Value, path: &[String]) {
    let Some((last, parents)) = path.split_last() else { return };
    let holder = parents.iter().try_fold(value, |node, step| match node {
        Value::Array(items) => items.get_mut(step.parse::<usize>().ok()?),
        Value::Object(object) => object.get_mut(step),
        _ => None,
    });
    if let Some(Value::Object(object)) = holder {
        object.remove(last);
    }
}

fn declares_property(schema: &Value, key: &str) -> bool {
    let declares = |schema: &Value| schema.get("properties").and_then(Value::as_object).is_some_and(|p| p.contains_key(key));
    match schema.get("anyOf").and_then(Value::as_array) {
        Some(arms) => arms.iter().any(declares),
        None => declares(schema),
    }
}

/// Every top-level property `schema` declares, in declaration order: its
/// own, or each root-union arm's, first arm first.
fn top_level_keys(schema: &Value) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let arms: Vec<&Value> = match schema.get("anyOf").and_then(Value::as_array) {
        Some(arms) => arms.iter().collect(),
        None => vec![schema],
    };
    for arm in arms {
        for key in arm.get("properties").and_then(Value::as_object).into_iter().flat_map(serde_json::Map::keys) {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
    }
    keys
}

/// The imported-default files of the layer that won each top-level property
/// (`origins`, see [`build_origin_map_with_triggers`]): the document's, or
/// the last trigger's that declares it. A root pattern or catch-all key
/// (`<pattern::RE>`, `<string::RE>`), which `origins` cannot name, keeps the
/// document's entry, else the last trigger's, so
/// [`simplified_schema::resolve::default_file_at`] finds it for a key the
/// pattern matches; each layer's root patterns are kept with the layer, for
/// a default no import brought. The baseline imports no file.
fn build_default_files(
    resolved: Option<&simplified_schema::resolve::ResolvedSchema>,
    trigger_layers: &[TriggerLayer],
    origins: &SchemaOriginMap,
) -> DefaultSites {
    let mut out = simplified_schema::resolve::DefaultFiles::new();
    let mut contested = simplified_schema::resolve::ContestedDefaults::new();
    for (key, origin) in origins {
        let files = match origin.kind {
            simplified_schema::SchemaOriginKind::Document | simplified_schema::SchemaOriginKind::ReferencedFile => {
                resolved.map(|document| (&document.default_files, &document.contested_defaults))
            }
            simplified_schema::SchemaOriginKind::Trigger => trigger_layers
                .iter()
                .rev()
                .find(|layer| declares_property(&layer.json_schema, key))
                .map(|layer| (&layer.default_files, &layer.contested_defaults)),
            simplified_schema::SchemaOriginKind::Baseline => None,
        };
        let Some((files, sites)) = files else { continue };
        contested.extend(
            sites
                .iter()
                .filter(|(path, _)| path.first() == Some(key))
                .map(|(path, sites)| (path.clone(), sites.clone())),
        );
        out.extend(
            files
                .iter()
                .filter(|(path, _)| path.first() == Some(key))
                .map(|(path, file)| (path.clone(), file.clone())),
        );
    }
    let layers = resolved.map(|document| &document.default_files).into_iter().chain(trigger_layers.iter().rev().map(|layer| &layer.default_files));
    for files in layers {
        for (path, file) in files {
            if path.first().is_some_and(|segment| segment.starts_with('<')) {
                out.entry(path.clone()).or_insert_with(|| file.clone());
            }
        }
    }
    let layers = resolved
        .map(|document| &document.contested_defaults)
        .into_iter()
        .chain(trigger_layers.iter().rev().map(|layer| &layer.contested_defaults));
    for sites in layers {
        for (path, sites) in sites {
            if path.first().is_some_and(|segment| segment.starts_with('<')) {
                contested.entry(path.clone()).or_insert_with(|| sites.clone());
            }
        }
    }
    let mut root_patterns = Vec::new();
    let layers = resolved
        .map(|document| (&document.json_schema, document.origin.clone()))
        .into_iter()
        .chain(trigger_layers.iter().rev().map(|layer| (&*layer.json_schema, SchemaOrigin::for_trigger(&layer.source))));
    for (schema, origin) in layers {
        let arms: Vec<&Value> = match schema.get("anyOf").and_then(Value::as_array) {
            Some(arms) => arms.iter().collect(),
            None => vec![schema],
        };
        for arm in arms {
            for pattern in arm.get("patternProperties").and_then(Value::as_object).into_iter().flat_map(serde_json::Map::keys) {
                root_patterns.push((pattern.clone(), origin.clone()));
            }
        }
    }
    DefaultSites { files: out, contested, root_patterns }
}

/// Where the defaults of an effective schema are declared: the files of
/// imported defaults ([`build_default_files`]) and, for a default no import
/// brought, the layer declaring it.
///
/// A top-level key one layer (or root-union alternative) declares literally
/// can also match another's root pattern. Its default is the declaration
/// the default's schema location names (the alternative the value selects);
/// when that location does not say, the literal declaration's if it declares
/// a default at that path, as validation prefers a literal key, and
/// otherwise the pattern's. Only that declaration's files and layer are
/// consulted.
#[derive(Debug, Default)]
struct DefaultSites {
    files: simplified_schema::resolve::DefaultFiles,
    /// The paths union arms default from different files.
    contested: simplified_schema::resolve::ContestedDefaults,
    /// Each layer's root pattern expressions with the layer's origin, the
    /// document's first, then the triggers', last first.
    root_patterns: Vec<(String, SchemaOrigin)>,
}

impl DefaultSites {
    /// The origin of the default at `path`, declared at `pointer`, of the
    /// effective `schema`, whose top-level literal keys are `origins`'.
    fn origin(
        &self,
        schema: &Value,
        origins: &SchemaOriginMap,
        path: &[String],
        pointer: &str,
        completed: &Value,
    ) -> Option<SchemaOrigin> {
        let first = path.first()?;
        let literal = origins.get(first);
        let pattern_declares = literal.is_some()
            && self.matching_root_pattern(first).is_some()
            && top_level_declaration(pointer).unwrap_or_else(|| !literal_declares_default(schema, path));
        let kept = |key: &str| if pattern_declares { key.starts_with('<') } else { literal.is_none() || key == first };
        let found = match self.contested_among(path, kept, completed) {
            Some(file) => file,
            None if pattern_declares || literal.is_some() => self.file_among(path, kept),
            None => simplified_schema::resolve::default_file_at(&self.files, path).cloned(),
        };
        match found {
            Some(file) => Some(SchemaOrigin::referenced_file(file)),
            None if pattern_declares || literal.is_none() => {
                self.matching_root_pattern(first).cloned().or_else(|| literal.cloned())
            }
            None => literal.cloned(),
        }
    }

    /// [`simplified_schema::resolve::default_file_at`] among the entries
    /// whose top-level segment `keep` accepts.
    fn file_among(&self, path: &[String], keep: impl Fn(&str) -> bool) -> Option<PathBuf> {
        let kept = |key: &Vec<String>| key.first().is_some_and(|segment| keep(segment));
        if self.files.keys().all(kept) {
            return simplified_schema::resolve::default_file_at(&self.files, path).cloned();
        }
        let kept: simplified_schema::resolve::DefaultFiles =
            self.files.iter().filter(|(key, _)| kept(key)).map(|(key, file)| (key.clone(), file.clone())).collect();
        simplified_schema::resolve::default_file_at(&kept, path).cloned()
    }

    /// [`simplified_schema::resolve::contested_default_at`] among the entries
    /// whose top-level segment `keep` accepts.
    fn contested_among(&self, path: &[String], keep: impl Fn(&str) -> bool, completed: &Value) -> Option<Option<PathBuf>> {
        if self.contested.is_empty() {
            return None;
        }
        let kept: simplified_schema::resolve::ContestedDefaults = self
            .contested
            .iter()
            .filter(|(key, _)| key.first().is_some_and(|segment| keep(segment)))
            .map(|(key, sites)| (key.clone(), sites.clone()))
            .collect();
        simplified_schema::resolve::contested_default_at(&kept, path, completed)
    }

    /// The origin of the highest layer whose root pattern matches `key`.
    fn matching_root_pattern(&self, key: &str) -> Option<&SchemaOrigin> {
        self.root_patterns
            .iter()
            .find(|(pattern, _)| fancy_regex::Regex::new(pattern).is_ok_and(|regex| regex.is_match(key).unwrap_or(false)))
            .map(|(_, origin)| origin)
    }
}

/// Whether the `default` keyword at `pointer` of an effective schema lies
/// under a root pattern (`true`) or a literal top-level property (`false`),
/// past at most one root-union alternative; `None` when the location says
/// neither (a definition reached through a reference).
fn top_level_declaration(pointer: &str) -> Option<bool> {
    let mut segments = pointer.strip_prefix('/')?.split('/');
    let mut keyword = segments.next()?;
    if keyword == "anyOf" {
        segments.next()?.parse::<usize>().ok()?;
        keyword = segments.next()?;
    }
    match keyword {
        "patternProperties" => Some(true),
        "properties" => Some(false),
        _ => None,
    }
}

/// Whether the literal top-level property `path[0]` of `schema` (or of one
/// of its root-union arms) declares a default at `path`.
fn literal_declares_default(schema: &Value, path: &[String]) -> bool {
    let Some((first, rest)) = path.split_first() else { return false };
    let arms: Vec<&Value> = match schema.get("anyOf").and_then(Value::as_array) {
        Some(arms) => arms.iter().collect(),
        None => vec![schema],
    };
    arms.iter()
        .filter_map(|arm| arm.get("properties").and_then(|properties| properties.get(first)))
        .any(|node| declares_default_at(schema, node, rest, 0))
}

/// Whether `node` of the lowered `root` declares a default at `rest`,
/// following local references and `allOf`/`anyOf`/`oneOf` members.
fn declares_default_at(root: &Value, node: &Value, rest: &[String], depth: usize) -> bool {
    const MAX_DEPTH: usize = 64;
    let Some(map) = node.as_object() else { return false };
    if depth > MAX_DEPTH {
        return false;
    }
    let referenced = map
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| reference.strip_prefix('#'))
        .and_then(|pointer| root.pointer(pointer));
    let members = ["allOf", "anyOf", "oneOf"]
        .into_iter()
        .filter_map(|keyword| map.get(keyword).and_then(Value::as_array))
        .flatten();
    if referenced.into_iter().chain(members).any(|member| declares_default_at(root, member, rest, depth + 1)) {
        return true;
    }
    let Some((step, more)) = rest.split_first() else { return map.contains_key("default") };
    let mut children: Vec<&Value> = Vec::new();
    if let Some(child) = map.get("properties").and_then(|properties| properties.get(step)) {
        children.push(child);
    } else {
        let patterns: Vec<&Value> = map
            .get("patternProperties")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(pattern, _)| fancy_regex::Regex::new(pattern).is_ok_and(|regex| regex.is_match(step).unwrap_or(false)))
            .map(|(_, child)| child)
            .collect();
        if patterns.is_empty() {
            children.extend(map.get("additionalProperties").filter(|child| child.is_object()));
        }
        children.extend(patterns);
    }
    if let Ok(index) = step.parse::<usize>() {
        match map.get("prefixItems").and_then(Value::as_array).and_then(|items| items.get(index)) {
            Some(item) => children.push(item),
            None => children.extend(map.get("items").filter(|child| child.is_object())),
        }
    }
    children.into_iter().any(|child| declares_default_at(root, child, more, depth + 1))
}

/// Collects all dependency edges for an effective schema: the document
/// `$schema`'s imports + examples + referenced files, plus each file
/// trigger's envelope + payload dependencies. An embedded trigger adds none:
/// it cannot change while the host runs. Sorted and deduplicated.
fn build_dependencies(
    resolved: Option<&simplified_schema::resolve::ResolvedSchema>,
    trigger_layers: &[TriggerLayer],
) -> Vec<PathBuf> {
    let mut deps: Vec<PathBuf> = Vec::new();
    if let Some(r) = resolved {
        deps.extend(r.imports.iter().cloned());
        deps.extend(r.examples.iter().cloned());
        deps.extend(r.referenced_files.iter().cloned());
    }
    for layer in trigger_layers {
        deps.extend(layer.source.path().map(Path::to_path_buf));
        deps.extend(layer.dependencies.iter().cloned());
    }
    deps.sort();
    deps.dedup();
    deps
}

fn build_advisories(
    baseline: Option<&BaselineSchema>,
    trigger_layers: &[TriggerLayer],
    resolved: Option<&simplified_schema::resolve::ResolvedSchema>,
) -> Vec<SchemaAdvisory> {
    let mut advisories = BTreeSet::new();
    if let Some(baseline) = baseline {
        advisories.extend(baseline.advisories.iter().cloned());
    }
    for layer in trigger_layers {
        advisories.extend(layer.advisories.iter().cloned());
    }
    if let Some(resolved) = resolved {
        advisories.extend(resolved.advisories.iter().cloned());
    }
    advisories.into_iter().collect()
}

/// The [`PositionMap`] for one validation source snapshot.
///
/// Positions come from the bytes the document was loaded from, so lines count
/// the complete file, opening `---` included, and CRLF offsets stay exact.
/// They name where a path was authored even after an assignment or coercion
/// replaced its value. Without loaded text, the retained frontmatter YAML is
/// used, offset by the opening delimiter line; a programmatically constructed
/// document is located in its serialized view.
/// Whether any string in `value` contains `{{`: only such a `$schema` can
/// hold a slot to position.
fn mentions_slot(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains("{{"),
        Value::Array(items) => items.iter().any(mentions_slot),
        Value::Object(map) => map.values().any(mentions_slot),
        _ => false,
    }
}

/// Where `source`'s own frontmatter `$schema` is written: the text it was
/// loaded from and its frontmatter block, so the slots of an inline
/// `$schema` are positioned in the document. `None` for a document with no
/// loaded text or frontmatter block; the library then claims no position.
fn authored_document_schema(source: &Markdown) -> Option<simplified_schema::resolve::AuthoredSchemaValue> {
    let text = source.loaded_source()?.text.clone();
    let block = crate::markdown::extract_frontmatter_block(&text).ok().flatten()?;
    let file = match source.source() {
        Some(ComposeSource::File(path)) => Some(path.clone()),
        _ => None,
    };
    Some(simplified_schema::resolve::AuthoredSchemaValue { file, mapping: block.yaml_span.clone(), text })
}

pub(crate) fn positions_for(source: &Markdown) -> PositionMap {
    // The raw YAML's first line is the file's second: the opening `---` is
    // line 1.
    const RAW_SOURCE_BASE_LINE: u32 = 2;
    crate::note_work!(PositionMapBuild);
    let frontmatter = source.frontmatter();
    // Loaded text is kept even when frontmatter parsing failed, so only a
    // parsed frontmatter's own source may be projected.
    if let Some(raw) = frontmatter.raw_source() {
        let orders = frontmatter.mapping_orders();
        let projected = match source.loaded_source() {
            Some(loaded) => crate::markdown::extract_frontmatter_block(&loaded.text)
                .ok()
                .flatten()
                .and_then(|block| {
                    PositionMap::project(&loaded.text, block.yaml_span.clone(), 1, orders)
                }),
            None => PositionMap::project(raw, 0..raw.len(), RAW_SOURCE_BASE_LINE, orders),
        };
        return projected.unwrap_or_else(|| PositionMap::top_level(raw, RAW_SOURCE_BASE_LINE));
    }

    // Programmatically constructed documents never went through the parser;
    // line numbers refer to the canonicalised view.
    let map = source.frontmatter().as_map();
    if map.is_empty() {
        return PositionMap::new();
    }
    let mut yaml_map = serde_yaml_ng::Mapping::new();
    for (k, v) in map {
        yaml_map.insert(
            serde_yaml_ng::Value::String(k.clone()),
            json_to_yaml_value(v),
        );
    }
    let yaml_value = serde_yaml_ng::Value::Mapping(yaml_map);
    match serde_yaml_ng::to_string(&yaml_value) {
        Ok(rendered) => PositionMap::project(
            &rendered,
            0..rendered.len(),
            1,
            &crate::markdown::MappingOrders::collect(&yaml_value),
        )
        .unwrap_or_else(|| PositionMap::top_level(&rendered, 1)),
        Err(_) => PositionMap::new(),
    }
}

fn json_to_yaml_value(value: &Value) -> serde_yaml_ng::Value {
    match value {
        Value::Null => serde_yaml_ng::Value::Null,
        Value::Bool(b) => serde_yaml_ng::Value::Bool(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                serde_yaml_ng::Value::Number(serde_yaml_ng::Number::from(i))
            } else if let Some(u) = n.as_u64() {
                serde_yaml_ng::Value::Number(serde_yaml_ng::Number::from(u))
            } else if let Some(f) = n.as_f64() {
                serde_yaml_ng::Value::Number(serde_yaml_ng::Number::from(f))
            } else {
                serde_yaml_ng::Value::Null
            }
        }
        Value::String(s) => serde_yaml_ng::Value::String(s.clone()),
        Value::Array(items) => {
            serde_yaml_ng::Value::Sequence(items.iter().map(json_to_yaml_value).collect())
        }
        Value::Object(map) => {
            let mut out = serde_yaml_ng::Mapping::new();
            for (k, v) in map {
                out.insert(
                    serde_yaml_ng::Value::String(k.clone()),
                    json_to_yaml_value(v),
                );
            }
            serde_yaml_ng::Value::Mapping(out)
        }
    }
}

/// The directory a document's file values resolve from: its own, else the
/// request context's `cwd`.
/// The document's file, when it has one.
fn document_path(source: &Markdown) -> Option<&Path> {
    match source.source() {
        Some(ComposeSource::File(path)) => Some(path.as_path()),
        _ => None,
    }
}

fn base_dir_for(source: &Markdown, context: &biscuit_file::FileResolutionContext) -> PathBuf {
    let cwd = context.cwd();
    match source.source() {
        Some(ComposeSource::File(path)) => match path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            // A source loaded at its canonical path (macOS `/private/var`)
            // beside a context spelled `/var` would sit outside that
            // context's tree; the context's spelling of the same folder wins.
            Some(parent) if parent != cwd && same_folder(parent, cwd) => cwd.to_path_buf(),
            Some(parent) => parent.to_path_buf(),
            None => cwd.to_path_buf(),
        },
        _ => cwd.to_path_buf(),
    }
}

fn same_folder(a: &Path, b: &Path) -> bool {
    match (biscuit_file::canonicalize_simplified(a), biscuit_file::canonicalize_simplified(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// `source`'s frontmatter as the value a schema judges: everything but the
/// `$schema` control key.
pub fn frontmatter_as_json(source: &Markdown) -> Value {
    let map = source.frontmatter().as_map();
    let mut object = serde_json::Map::with_capacity(map.len());
    for (k, v) in map {
        // The Darkmatter `$schema` control key is not document data — strip
        // it before validation so raw JSON Schema baselines with
        // `additionalProperties: false` don't reject every document.
        if k == "$schema" {
            continue;
        }
        object.insert(k.clone(), v.clone());
    }
    Value::Object(object)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod claudine_compat_tests {
    use super::*;
    use simplified_schema::{Constraint, SchemaOriginKind};
    use crate::markdown::Markdown;

    fn md_with_schema(yaml_body: &str) -> Markdown {
        let content = format!("---\n{yaml_body}---\nbody\n");
        let md: Markdown = content.as_str().into();
        md
    }

    #[test]
    fn validates_inline_schema_success() {
        let md = md_with_schema("$schema:\n  title: 'string(required)'\ntitle: Hello\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()));
        let report = api.validate(&md).unwrap();
        assert!(report.valid, "expected valid: {:?}", report.problems);
    }

    #[test]
    fn validates_inline_schema_missing_required() {
        let md = md_with_schema("$schema:\n  title: 'string(required)'\nother: stuff\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()));
        let report = api.validate(&md).unwrap();
        assert!(!report.valid);
        assert!(!report.problems.is_empty());
    }

    #[test]
    fn no_schema_no_baseline_is_vacuously_valid() {
        let md = md_with_schema("name: alice\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()));
        let report = api.validate(&md).unwrap();
        assert!(report.valid);
        assert!(report.problems.is_empty());
    }

    #[test]
    fn baseline_applies_when_document_has_no_schema() {
        let md = md_with_schema("title: hi\n");
        let baseline = SchemaRoot::Single(SchemaShape {
            properties: {
                let mut m = indexmap::IndexMap::new();
                m.insert(
                    "owner".into(),
                    PropertyDef::Single(PropertyAtom {
                        ty: TypeExpr::Primitive(SimplifiedType::String),
                        is_array: false,
                        constraints: vec![Constraint::Required],
                        array_constraints: vec![],
                        description: None,
                    }),
                );
                m
            },
            ..Default::default()
        });
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir())).with_baseline(baseline).unwrap();
        let report = api.validate(&md).unwrap();
        assert!(!report.valid);
        assert!(
            report
                .problems
                .iter()
                .any(|p| p.message.to_ascii_lowercase().contains("owner"))
        );
    }

    #[test]
    fn baseline_merges_with_document_schema() {
        let md = md_with_schema("$schema:\n  title: 'string(required)'\ntitle: hi\n");
        let baseline = SchemaRoot::Single(SchemaShape {
            properties: {
                let mut m = indexmap::IndexMap::new();
                m.insert(
                    "owner".into(),
                    PropertyDef::Single(PropertyAtom {
                        ty: TypeExpr::Primitive(SimplifiedType::String),
                        is_array: false,
                        constraints: vec![Constraint::Required],
                        array_constraints: vec![],
                        description: None,
                    }),
                );
                m
            },
            ..Default::default()
        });
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir())).with_baseline(baseline).unwrap();
        let report = api.validate(&md).unwrap();
        assert!(!report.valid);
        assert!(
            report
                .problems
                .iter()
                .any(|p| p.message.to_ascii_lowercase().contains("owner"))
        );
    }

    #[test]
    fn validator_cache_reuses_across_documents() {
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()));
        let md1 = md_with_schema("$schema:\n  x: number\nx: 1\n");
        let md2 = md_with_schema("$schema:\n  x: number\nx: 2\n");
        api.validate(&md1).unwrap();
        api.validate(&md2).unwrap();
        assert_eq!(api.cache().len(), 1);
    }

    #[test]
    fn coerces_boolish_string_against_inline_schema() {
        let md = md_with_schema("$schema:\n  flag: boolean\nflag: \"true\"\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()));
        let report = api.validate(&md).unwrap();
        assert!(report.valid, "expected valid: {:?}", report.problems);
    }

    #[test]
    fn coerces_numeric_string_against_inline_schema() {
        let md = md_with_schema("$schema:\n  n: number\nn: \"42\"\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()));
        let report = api.validate(&md).unwrap();
        assert!(report.valid, "expected valid: {:?}", report.problems);
    }

    #[test]
    fn non_boolean_word_still_reports_type_problem() {
        let md = md_with_schema("$schema:\n  flag: boolean(required)\nflag: \"maybe\"\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()));
        let report = api.validate(&md).unwrap();
        assert!(!report.valid);
        assert!(
            report
                .problems
                .iter()
                .any(|p| p.kind == ValidationProblemKind::Type && p.path == "/flag"),
            "expected Type problem on /flag: {:?}",
            report.problems
        );
    }

    #[test]
    fn coerces_baseline_merged_field_without_document_schema() {
        // Document has no `$schema`; the boolean field comes solely from the
        // baseline. Coercion reads the post-merge json_schema, so it fires even
        // though the document's `simplified` AST never declares `enabled`.
        let md = md_with_schema("enabled: \"false\"\n");
        let baseline = SchemaRoot::Single(SchemaShape {
            properties: {
                let mut m = indexmap::IndexMap::new();
                m.insert(
                    "enabled".into(),
                    PropertyDef::Single(PropertyAtom {
                        ty: TypeExpr::Primitive(SimplifiedType::Boolean),
                        is_array: false,
                        constraints: vec![],
                        array_constraints: vec![],
                        description: None,
                    }),
                );
                m
            },
            ..Default::default()
        });
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir())).with_baseline(baseline).unwrap();
        let report = api.validate(&md).unwrap();
        assert!(report.valid, "expected valid: {:?}", report.problems);
    }

    #[test]
    fn coerces_raw_json_schema_baseline_with_no_simplified_ast() {
        // Raw JSON Schema baseline → `simplified` is None on the effective
        // schema. Coercion never consults the AST, so the boolish string still
        // coerces to a real boolean and validates.
        let md = md_with_schema("flag: \"true\"\n");
        let raw = serde_json::json!({
            "type": "object",
            "properties": { "flag": {"type": "boolean"} }
        });
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .with_baseline_json_schema(raw)
            .unwrap();
        let effective = api.effective_for(&md).unwrap().unwrap();
        assert!(
            effective.simplified.is_none(),
            "raw JSON Schema baseline should have no simplified AST"
        );
        let report = api.validate(&md).unwrap();
        assert!(report.valid, "expected valid: {:?}", report.problems);
    }

    #[test]
    fn enriches_problem_with_property_description() {
        // End-to-end: the SimplifiedSchema `->` description surfaces on the
        // populated `ValidationProblem.description`.
        let md = md_with_schema(
            "$schema:\n  title: 'string(required) -> The headline shown in listings'\nother: x\n",
        );
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()));
        let report = api.validate(&md).unwrap();
        assert!(!report.valid);
        assert!(
            report
                .problems
                .iter()
                .any(|p| p.description.as_deref() == Some("The headline shown in listings")),
            "expected a populated description: {:?}",
            report.problems
        );
    }

    #[test]
    fn description_equal_to_message_is_suppressed() {
        // Decision #9: a description byte-for-byte equal to the rendered message
        // is dropped so the same sentence is not printed twice. The missing
        // `title` message is `"title" is a required property`.
        let md = md_with_schema("other: x\n");
        let raw = serde_json::json!({
            "type": "object",
            "properties": {
                "title": { "type": "string", "description": "\"title\" is a required property" }
            },
            "required": ["title"]
        });
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .with_baseline_json_schema(raw)
            .unwrap();
        let report = api.validate(&md).unwrap();
        let problem = report
            .problems
            .iter()
            .find(|p| p.property.as_deref() == Some("title"))
            .expect("missing-title problem");
        assert_eq!(problem.message, "\"title\" is a required property");
        assert_eq!(
            problem.description, None,
            "description equal to the message must be suppressed"
        );
    }

    #[test]
    fn whitespace_only_description_is_suppressed() {
        // Decision #8: a whitespace-only description renders nothing.
        let md = md_with_schema("title:\n  - 1\n  - 2\n");
        let raw = serde_json::json!({
            "type": "object",
            "properties": {
                "title": { "type": "string", "description": "   " }
            }
        });
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .with_baseline_json_schema(raw)
            .unwrap();
        let report = api.validate(&md).unwrap();
        let problem = report
            .problems
            .iter()
            .find(|p| p.path == "/title")
            .expect("title type problem");
        assert_eq!(
            problem.description, None,
            "whitespace-only description must be suppressed"
        );
    }

    // ── file_ref_fallback_dir threading (Phase 2 Track B) ───────────────

    /// A `file`-typed schema property value is **not** resolved via the
    /// captured launch-area fallback (D2): the launch area is not a resolution
    /// input for a reference authored inside the document. A value present only
    /// under the fallback (and not under the context's `cwd`, which anchors this
    /// sourceless document) fails validation.
    #[test]
    fn file_format_does_not_resolve_via_launch_area_fallback() {
        let launch_dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(launch_dir.path().join("spec.md"), "# Spec\n").expect("write spec");
        let unrelated_dir = tempfile::tempdir().expect("tempdir");

        let md = md_with_schema("$schema:\n  spec: 'file(eager; required)'\nspec: spec.md\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(unrelated_dir.path()))
            .with_file_ref_fallback_dir(launch_dir.path().to_path_buf());
        let report = api.validate(&md).expect("validate");

        assert!(
            !report.valid,
            "the launch-area fallback must not resolve a document-authored file reference: {:?}",
            report.problems,
        );
    }

    /// A `file`-typed schema property value that exists under the context's
    /// `cwd` but NOT under the prompt directory fails validation — proving the
    /// document base directory (not the context's `cwd`, and not the inert
    /// launch-area anchor) drives resolution. The prompt has a real file source
    /// in a third directory so its `base_dir` is distinct from the `cwd`.
    #[test]
    fn file_format_rejects_when_not_under_document_base() {
        let prompt_dir = tempfile::tempdir().expect("tempdir");
        let fallback_dir = tempfile::tempdir().expect("tempdir");
        let cwd_dir = tempfile::tempdir().expect("tempdir");
        // File exists under the context cwd but NOT under the prompt dir or the fallback dir.
        std::fs::write(cwd_dir.path().join("ambient.md"), "# Ambient\n").expect("write");

        let md = prompt_with_source(prompt_dir.path(), "$schema:\n  spec: 'file(eager; required)'\nspec: ambient.md\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(cwd_dir.path()))
            .with_file_ref_fallback_dir(fallback_dir.path().to_path_buf());
        let report = api.validate(&md).expect("validate");

        assert!(
            !report.valid,
            "expected validation to fail because ambient.md is under neither the prompt dir nor the fallback dir: {:?}",
            report.problems,
        );
    }

    /// `$schema: ./schema.yaml` is explicitly source-relative. Captured launch
    /// metadata is not a candidate for a schema reference.
    #[test]
    fn explicit_schema_reference_ignores_launch_anchor() {
        let doc_dir = tempfile::tempdir().expect("tempdir");
        let fallback_dir = tempfile::tempdir().expect("tempdir");
        // schema.yaml lives ONLY in the document dir.
        std::fs::write(
            doc_dir.path().join("schema.yaml"),
            "$schema:\n  title: string(required)\n",
        )
        .expect("write schema");
        let doc_path = doc_dir.path().join("doc.md");
        std::fs::write(
            &doc_path,
            "---\n$schema: ./schema.yaml\ntitle: Hello\n---\nbody\n",
        )
        .expect("write doc");

        let md = Markdown::try_from(doc_path.as_path()).expect("read doc");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(doc_dir.path()))
            .with_file_ref_fallback_dir(fallback_dir.path().to_path_buf());
        let report = api.validate(&md).expect("validate");
        assert!(
            report.valid,
            "explicit $schema reference must resolve from the document directory: {:?}",
            report.problems,
        );
    }

    /// A root-union `$schema` string arm with `./` remains explicitly
    /// source-relative and does not search captured launch metadata.
    #[test]
    fn explicit_root_union_schema_arm_ignores_launch_anchor() {
        let doc_dir = tempfile::tempdir().expect("tempdir");
        let fallback_dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            doc_dir.path().join("arm-a.yaml"),
            "$schema:\n  kind: string(required)\n",
        )
        .expect("write arm-a");
        let doc_path = doc_dir.path().join("doc.md");
        std::fs::write(
            &doc_path,
            "---\n$schema:\n  - ./arm-a.yaml\n  - fallback: string\nkind: feature\n---\nbody\n",
        )
        .expect("write doc");

        let md = Markdown::try_from(doc_path.as_path()).expect("read doc");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(doc_dir.path()))
            .with_file_ref_fallback_dir(fallback_dir.path().to_path_buf());
        let report = api.validate(&md).expect("validate");
        assert!(
            report.valid,
            "root-union string arm must resolve from the document dir: {:?}",
            report.problems,
        );
    }

    /// Returns file-backed Markdown with `dir` as its source directory.
    fn prompt_with_source(dir: &std::path::Path, frontmatter: &str) -> Markdown {
        let path = dir.join("prompt.md");
        std::fs::write(&path, format!("---\n{frontmatter}---\nbody\n")).expect("write prompt");
        Markdown::try_from(path.as_path()).expect("read prompt")
    }

    /// Captured launch metadata does not displace a valid source-local
    /// candidate when no repository candidate exists.
    #[test]
    fn file_property_ignores_launch_copy_when_source_exists() {
        let prompt_dir = tempfile::tempdir().expect("tempdir");
        let fallback_dir = tempfile::tempdir().expect("tempdir");
        let unrelated = tempfile::tempdir().expect("tempdir");
        std::fs::write(prompt_dir.path().join("spec.md"), "# prompt copy\n").expect("write prompt spec");
        std::fs::write(fallback_dir.path().join("spec.md"), "# fallback copy\n").expect("write fallback spec");

        let md = prompt_with_source(prompt_dir.path(), "$schema:\n  spec: 'file(eager; required)'\nspec: spec.md\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(unrelated.path()))
            .with_file_ref_fallback_dir(fallback_dir.path().to_path_buf());
        let report = api.validate(&md).expect("validate");
        assert!(
            report.valid,
            "the source-local file value must validate independently of the launch copy: {:?}",
            report.problems,
        );
    }

    /// A source-local `file` value validates when no repository candidate
    /// exists, independently of captured launch metadata and the context's `cwd`.
    #[test]
    fn file_property_present_only_in_prompt_dir_validates() {
        let prompt_dir = tempfile::tempdir().expect("tempdir");
        let fallback_dir = tempfile::tempdir().expect("tempdir");
        let unrelated = tempfile::tempdir().expect("tempdir");
        std::fs::write(prompt_dir.path().join("local.md"), "# local\n").expect("write local");

        let md = prompt_with_source(prompt_dir.path(), "$schema:\n  spec: 'file(eager; required)'\nspec: ./local.md\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(unrelated.path()))
            .with_file_ref_fallback_dir(fallback_dir.path().to_path_buf());
        let report = api.validate(&md).expect("validate");
        assert!(
            report.valid,
            "a file value beside the prompt must validate even with a fallback set: {:?}",
            report.problems,
        );
    }

    /// A `file` value that exists ONLY under the launch-area fallback (not the
    /// prompt directory) does **not** validate: per D2 the launch area is not a
    /// resolution input for a document-authored reference. Independent of the
    /// context's `cwd`.
    #[test]
    fn file_property_present_only_in_fallback_does_not_validate() {
        let prompt_dir = tempfile::tempdir().expect("tempdir");
        let fallback_dir = tempfile::tempdir().expect("tempdir");
        let unrelated = tempfile::tempdir().expect("tempdir");
        std::fs::write(fallback_dir.path().join("caller.md"), "# caller\n").expect("write caller");

        let md = prompt_with_source(prompt_dir.path(), "$schema:\n  spec: 'file(eager; required)'\nspec: caller.md\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(unrelated.path()))
            .with_file_ref_fallback_dir(fallback_dir.path().to_path_buf());
        let report = api.validate(&md).expect("validate");
        assert!(
            !report.valid,
            "a file value present only under the launch-area fallback must not validate: {:?}",
            report.problems,
        );
    }

    /// Guard: with both a prompt-dir anchor and a fallback configured, a value
    /// that exists ONLY under the context's `cwd` (neither the prompt dir nor
    /// the fallback) must NOT validate — a sourced document never falls back to
    /// the `cwd`.
    #[test]
    fn file_property_present_only_in_cwd_does_not_validate() {
        let prompt_dir = tempfile::tempdir().expect("tempdir");
        let fallback_dir = tempfile::tempdir().expect("tempdir");
        let cwd_dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(cwd_dir.path().join("ambient.md"), "# ambient\n").expect("write ambient");

        let md = prompt_with_source(prompt_dir.path(), "$schema:\n  spec: 'file(eager; required)'\nspec: ambient.md\n");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(cwd_dir.path()))
            .with_file_ref_fallback_dir(fallback_dir.path().to_path_buf());
        let report = api.validate(&md).expect("validate");
        assert!(
            !report.valid,
            "a file value found only under the context cwd must NOT validate: {:?}",
            report.problems,
        );
    }

    // ── Phase 3: normalize_frontmatter + read-only validation contract ────

    /// Writes a `---\n{frontmatter}---\nbody\n` document to `dir/prompt.md`
    /// and returns the `EffectiveSchema` for it, with the prompt directory as
    /// `base_dir`.
    fn effective_for_prompt(
        dir: &std::path::Path,
        frontmatter: &str,
    ) -> EffectiveSchema {
        let path = dir.join("prompt.md");
        std::fs::write(&path, format!("---\n{frontmatter}---\nbody\n")).expect("write prompt");
        let md = Markdown::try_from(path.as_path()).expect("read prompt");
        DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir))
            .effective_for(&md)
            .expect("effective_for")
            .expect("schema present")
    }

    /// `normalize_frontmatter` rewrites a present eager-`file` value to its
    /// document-relative resolved path, and the caller's input `Value` is left
    /// byte-identical (Decision #3: pure).
    #[test]
    fn normalize_frontmatter_rewrites_eager_file_and_leaves_input_untouched() {
        let repo = tempfile::tempdir().expect("tempdir");
        // The repository marker provides the secondary implicit candidate.
        std::fs::create_dir_all(repo.path().join(".git")).expect("git marker");
        std::fs::create_dir_all(repo.path().join("area")).expect("area dir");
        std::fs::write(repo.path().join("area/spec.md"), "# Spec\n").expect("write spec");

        let effective = effective_for_prompt(
            &repo.path().join("area"),
            "$schema:\n  spec: 'file(eager; required)'\nspec: ./spec.md\n",
        );

        let input = serde_json::json!({ "spec": "./spec.md" });
        let snapshot = input.clone();
        let pending = HashSet::new();
        let outcome = effective.normalize_frontmatter(&input, &pending);
        assert!(outcome.changed, "expected the eager-file value to be rewritten");
        assert_eq!(outcome.value["spec"], serde_json::json!("spec.md"));
        // Decision #3: the caller's input is never mutated.
        assert_eq!(input, snapshot, "normalize_frontmatter must not mutate its input");
    }

    /// A `composition_pending` set containing the eager-file key leaves that
    /// key verbatim while a concrete sibling eager-file value is still
    /// rewritten (Decision #4).
    #[test]
    fn normalize_frontmatter_skips_pending_key_and_rewrites_sibling() {
        let repo = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(repo.path().join(".git")).expect("git marker");
        std::fs::create_dir_all(repo.path().join("area")).expect("area dir");
        std::fs::write(repo.path().join("area/spec.md"), "# Spec\n").expect("write spec");
        std::fs::write(repo.path().join("area/design.md"), "# Design\n").expect("write design");

        let effective = effective_for_prompt(
            &repo.path().join("area"),
            "$schema:\n  spec: 'file(eager; required)'\n  design: 'file(eager)'\nspec: ./spec.md\ndesign: ./design.md\n",
        );

        let input = serde_json::json!({
            "spec": "$(echo spec.md)",
            "design": "./design.md"
        });
        let pending: HashSet<String> = ["spec".to_string()].into_iter().collect();
        let outcome = effective.normalize_frontmatter(&input, &pending);
        assert!(outcome.changed, "concrete sibling must still be rewritten");
        // Pending key is left verbatim.
        assert_eq!(outcome.value["spec"], serde_json::json!("$(echo spec.md)"));
        // Concrete sibling is rewritten.
        assert_eq!(outcome.value["design"], serde_json::json!("design.md"));
    }

    /// Decision #3 regression: `validate_with_positions` keeps the documented
    /// read-only contract even when the schema has eager `file` properties.
    /// The caller's `serde_json::Value` is byte-identical afterward — the
    /// rewrite never runs inside validation.
    #[test]
    fn validate_with_positions_does_not_mutate_eager_file_input() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("spec.md"), "# Spec\n").expect("write spec");

        let effective = effective_for_prompt(
            dir.path(),
            "$schema:\n  spec: 'file(eager; required)'\nspec: ./spec.md\n",
        );

        let input = serde_json::json!({ "spec": "./spec.md" });
        let snapshot = input.clone();
        let report = effective.validate_with_positions(&input, &PositionMap::new());
        assert!(report.valid, "expected valid: {:?}", report.problems);
        assert_eq!(
            input, snapshot,
            "validate_with_positions must not mutate its input, even with eager-file properties",
        );
    }

    // ── Phase 4: wider read-only validation sweep ───────────────────────
    //
    // Complements the unit-level regression above with a wider call-site
    // sweep (spec Integration bullet 4): every validation-only entry point
    // keeps the documented read-only contract. The eager-`file` rewrite is
    // opt-in via `normalize_frontmatter`; it must never fire from a
    // validation-only call.

    /// `EffectiveSchema::validate` (the thin wrapper) does not mutate the
    /// caller's `serde_json::Value`, even when an eager-`file` property's
    /// raw value is eligible for rewriting.
    #[test]
    fn validate_does_not_mutate_eager_file_input() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("spec.md"), "# Spec\n").expect("write spec");

        let effective = effective_for_prompt(
            dir.path(),
            "$schema:\n  spec: 'file(eager; required)'\nspec: ./spec.md\n",
        );

        let input = serde_json::json!({ "spec": "./spec.md" });
        let snapshot = input.clone();
        let report = effective.validate(&input);
        assert!(report.valid, "expected valid: {:?}", report.problems);
        assert_eq!(
            input, snapshot,
            "validate must not mutate its input, even with eager-file properties",
        );
    }

    /// `DarkmatterSchemas::validate` (the top-level API) does not mutate the
    /// document's stored frontmatter, even when an eager-`file` property's
    /// raw value is eligible for rewriting. Compose owns the write-back; the
    /// validation-only library surface stays read-only.
    #[test]
    fn darkmatter_schemas_validate_does_not_mutate_eager_file_frontmatter() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("spec.md"), "# Spec\n").expect("write spec");
        let prompt_path = dir.path().join("prompt.md");
        std::fs::write(
            &prompt_path,
            "---\n$schema:\n  spec: 'file(eager; required)'\nspec: ./spec.md\n---\nbody\n",
        )
        .expect("write prompt");

        let md = Markdown::try_from(prompt_path.as_path()).expect("read prompt");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir.path()));
        let report = api.validate(&md).expect("validate");
        assert!(report.valid, "expected valid: {:?}", report.problems);
        // The stored frontmatter still carries the raw reference — the
        // rewrite only runs through `normalize_frontmatter` / compose.
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("./spec.md")),
            "DarkmatterSchemas::validate must not rewrite the stored eager-file value",
        );
    }

    #[test]
    fn darkmatter_schemas_validate_does_not_materialize_lazy_file_frontmatter() {
        let dir = tempfile::tempdir().expect("tempdir");
        let prompt_path = dir.path().join("prompt.md");
        std::fs::write(
            &prompt_path,
            "---\n$schema:\n  spec: file\nspec: missing.md\n---\nbody\n",
        )
        .expect("write prompt");

        let md = Markdown::try_from(prompt_path.as_path()).expect("read prompt");
        let report = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir.path())).validate(&md).expect("validate");
        assert!(report.valid, "expected valid: {:?}", report.problems);
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("missing.md")),
            "validation-only APIs must not materialize a lazy caller-style value",
        );
    }

    /// A root-union schema whose committed arm carries an eager-`file`
    /// property also keeps the read-only contract: validation reports
    /// validity without rewriting the caller's value.
    #[test]
    fn validate_root_union_eager_file_arm_does_not_mutate_input() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("spec.md"), "# Spec\n").expect("write spec");

        let effective = effective_for_prompt(
            dir.path(),
            "$schema:\n  - spec: 'file(eager; required)'\n    kind: 'string(required)'\nspec: ./spec.md\nkind: feature\n",
        );

        let input = serde_json::json!({ "spec": "./spec.md", "kind": "feature" });
        let snapshot = input.clone();
        let report = effective.validate(&input);
        assert!(report.valid, "expected valid: {:?}", report.problems);
        assert_eq!(
            input, snapshot,
            "validate must not mutate root-union eager-file input",
        );
    }

    // ── `generated` baseline integration (Phase 2) ─────────────────────────
    //
    // End-to-end at the public `DarkmatterSchemas` API: an authored document
    // omitting a baseline `ctx.today` `generated; required` property validates
    // cleanly (spec semantics point 1), while a wrongly-typed `ctx.today`
    // value fails type validation (point 3).

    /// Builds a baseline `SchemaRoot` from a YAML body.
    fn baseline_from_yaml(yaml_body: &str) -> SchemaRoot {
        let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(yaml_body).expect("yaml parse");
        super::simplified::parse_yaml_schema(&value).expect("baseline schema parse")
    }

    #[test]
    fn baseline_generated_ctx_validates_when_authored_doc_omits_ctx() {
        let baseline = baseline_from_yaml(
            "ctx:\n  today: \"date(generated; required) -> today's date, host-supplied\"",
        );
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .with_baseline(baseline)
            .expect("baseline converts");

        // Authored document omits `ctx` entirely — validates (spec point 1).
        let md = md_with_schema("title: Hello\n");
        let report = api.validate(&md).expect("validate");
        assert!(
            report.valid,
            "authored doc omitting generated ctx must validate: {:?}",
            report.problems,
        );
    }

    #[test]
    fn baseline_generated_ctx_type_checks_wrongly_typed_value() {
        let baseline = baseline_from_yaml(
            "ctx:\n  today: \"date(generated; required) -> today's date, host-supplied\"",
        );
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .with_baseline(baseline)
            .expect("baseline converts");

        // Host supplies a wrongly-typed `ctx.today` — fails validation
        // (spec point 3: the non-nullable type semantics of `required` are
        // preserved even though static presence is suppressed). A numeric
        // value against `date` (`{ type: "string", format: "date" }`) is
        // rejected by the format/type check.
        let md = md_with_schema("ctx:\n  today: 42\n");
        let report = api.validate(&md).expect("validate");
        assert!(
            !report.valid,
            "wrongly-typed ctx.today must fail validation: {:?}",
            report.problems,
        );
        assert!(
            report
                .problems
                .iter()
                .any(|p| p.path == "/ctx/today"),
            "expected a problem on /ctx/today: {:?}",
            report.problems,
        );
    }

    #[test]
    fn baseline_generated_ctx_accepts_correctly_typed_value() {
        let baseline = baseline_from_yaml(
            "ctx:\n  today: \"date(generated; required) -> today's date, host-supplied\"",
        );
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .with_baseline(baseline)
            .expect("baseline converts");

        // Host supplies a correctly-typed `ctx.today` — validates.
        let md = md_with_schema("ctx:\n  today: 2026-07-04\n");
        let report = api.validate(&md).expect("validate");
        assert!(
            report.valid,
            "correctly-typed ctx.today must validate: {:?}",
            report.problems,
        );
    }

    // ── Phase 4: library base-schema accessors ───────────────────────────

    /// `darkmatter_base_schema()` returns a non-empty baseline schema with the
    /// expected top-level properties present (spec testing requirement 1).
    #[test]
    fn darkmatter_base_schema_returns_expected_properties() {
        let schema = super::darkmatter_base_schema();
        let shape = match schema {
            super::SchemaRoot::Single(s) => s,
            other => panic!("expected Single, got {other:?}"),
        };
        assert!(
            !shape.properties.is_empty(),
            "baseline schema must declare properties"
        );
        for key in ["$schema", "title", "ctx"] {
            assert!(
                shape.properties.contains_key(key),
                "baseline schema missing property `{key}`"
            );
        }
    }

    /// `darkmatter_base_json_schema()` returns a compiled JSON Schema that
    /// validates known-good frontmatter and rejects a wrongly-typed `title`
    /// (spec testing requirements 3 and 4).
    #[test]
    fn darkmatter_base_json_schema_validates_known_samples() {
        let json = super::darkmatter_base_json_schema();
        let validator = jsonschema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .build(&json)
            .expect("compiled baseline must build a validator");

        let valid = serde_json::json!({
            "title": "Hello",
            "draft": false,
            "tags": ["a", "b"],
        });
        assert!(
            validator.is_valid(&valid),
            "known-good frontmatter must validate"
        );

        let invalid_title = serde_json::json!({ "title": 42 });
        assert!(
            !validator.is_valid(&invalid_title),
            "wrongly-typed title must be rejected"
        );
    }

    /// `darkmatter_base_json_schema()` caches the converted value so repeated
    /// calls return an equivalent schema without re-parsing the YAML.
    #[test]
    fn darkmatter_base_json_schema_is_cached() {
        let a = super::darkmatter_base_json_schema();
        let b = super::darkmatter_base_json_schema();
        assert_eq!(a, b, "cached JSON schemas must be equal");
    }

    /// The compiled baseline allows unknown user-defined frontmatter keys
    /// (Non-Goal 1; spec testing requirement 5).
    #[test]
    fn darkmatter_base_json_schema_allows_unknown_keys() {
        let json = super::darkmatter_base_json_schema();
        let validator = jsonschema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .build(&json)
            .expect("compiled baseline must build a validator");

        let with_unknown = serde_json::json!({
            "custom_key": 42,
            "my_custom_namespace": { "nested": true },
        });
        assert!(
            validator.is_valid(&with_unknown),
            "unknown user keys must remain accepted"
        );
    }

    /// Document-level `$schema` definitions override baseline properties on
    /// conflict (Non-Goal 5; spec testing requirement 6).
    #[test]
    fn document_schema_overrides_baseline_title() {
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .with_baseline(super::darkmatter_base_schema())
            .expect("baseline converts");

        // Baseline says `title` is a string. The document redeclares it as a
        // number and supplies a number; validation must follow the document
        // schema, so this is valid.
        let md = md_with_schema("$schema:\n  title: number\ntitle: 42\n");
        let report = api.validate(&md).expect("validate");
        assert!(
            report.valid,
            "document schema should override baseline title type: {:?}",
            report.problems
        );
    }

    // ── R-5 Priority 3: validate_with_options pending + deferral ─────────

    fn effective_number_field() -> EffectiveSchema {
        let md = md_with_schema("$schema:\n  n: number\n");
        DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .effective_for(&md)
            .expect("effective_for")
            .expect("schema present")
    }

    #[test]
    fn validate_with_options_defers_shell_pending_value() {
        let effective = effective_number_field();
        let instance = serde_json::json!({ "n": "$(echo 1)" });
        let report = effective.validate_with_options(
            &instance,
            &PositionMap::new(),
            &ValidationOptions::default(),
        );
        assert!(report.valid, "shell-pending value deferred: {:?}", report.problems);
        assert_eq!(report.pending.len(), 1);
        assert_eq!(report.pending[0].key, "n");
        assert_eq!(report.pending[0].reason, PendingValueReason::ShellExpression);
        assert_eq!(report.pending[0].path.segments(), ["n"]);
    }

    #[test]
    fn validate_with_options_classifies_template_pending_value() {
        let effective = effective_number_field();
        let instance = serde_json::json!({ "n": "{{ x }}" });
        let report = effective.validate_with_options(
            &instance,
            &PositionMap::new(),
            &ValidationOptions::default(),
        );
        assert!(report.valid, "template-pending value deferred: {:?}", report.problems);
        assert_eq!(report.pending.len(), 1);
        assert_eq!(report.pending[0].reason, PendingValueReason::UnresolvedTemplate);
    }

    #[test]
    fn validate_with_options_judges_a_malformed_template_as_written() {
        let effective = effective_number_field();
        let instance = serde_json::json!({ "n": "{{ 1 + }}" });
        let report = effective.validate_with_options(
            &instance,
            &PositionMap::new(),
            &ValidationOptions::default(),
        );
        assert!(!report.valid, "a malformed template is never deferred");
        assert!(report.problems.iter().any(|p| p.path == "/n"), "{:?}", report.problems);
    }

    #[test]
    fn validate_with_options_judges_shell_text_compose_never_expands() {
        let effective = effective_number_field();
        for value in [serde_json::json!(["$(echo 1)"]), serde_json::json!("1 $(echo 1)")] {
            let instance = serde_json::json!({ "n": value });
            let report = effective.validate_with_options(
                &instance,
                &PositionMap::new(),
                &ValidationOptions::default(),
            );
            assert!(!report.valid, "{instance}: never-expanded shell text is judged");
            assert!(report.pending.is_empty(), "{instance}: {:?}", report.pending);
        }
    }

    #[test]
    fn validate_with_options_report_policy_keeps_pending_problem() {
        let effective = effective_number_field();
        let instance = serde_json::json!({ "n": "$(echo 1)" });
        let options = ValidationOptions {
            pending_policy: PendingPolicy::Report,
            excluded_keys: HashSet::new(),
        };
        let report =
            effective.validate_with_options(&instance, &PositionMap::new(), &options);
        assert!(!report.valid, "Report policy keeps the type problem");
        assert!(report.problems.iter().any(|p| p.path == "/n"));
        // The pending value is still surfaced as data.
        assert_eq!(report.pending.len(), 1);
    }

    #[test]
    fn validate_with_options_excludes_caller_owned_key() {
        let effective = effective_number_field();
        let instance = serde_json::json!({ "n": "not-a-number" });
        let options = ValidationOptions {
            pending_policy: PendingPolicy::Defer,
            excluded_keys: ["n".to_string()].into_iter().collect(),
        };
        let report =
            effective.validate_with_options(&instance, &PositionMap::new(), &options);
        assert!(report.valid, "excluded key's problem is dropped: {:?}", report.problems);
        // Excluded, not pending — the raw value holds no `$(...)`/`{{ }}`.
        assert!(report.pending.is_empty());
    }

    #[test]
    fn validate_with_options_coerced_value_passes_with_no_pending() {
        let effective = effective_number_field();
        // A coercible string is not pending and validates after coercion.
        let instance = serde_json::json!({ "n": "42" });
        let report = effective.validate_with_options(
            &instance,
            &PositionMap::new(),
            &ValidationOptions::default(),
        );
        assert!(report.valid, "{:?}", report.problems);
        assert!(report.pending.is_empty());
    }

    #[test]
    fn plain_validate_report_has_empty_pending() {
        // Compose-parity: the non-options entry points never populate `pending`.
        let effective = effective_number_field();
        let report = effective.validate(&serde_json::json!({ "n": 1 }));
        assert!(report.pending.is_empty());
    }

    // ── R-5 Priority 2: schema origins ──────────────────────────────────

    #[test]
    fn origins_attribute_document_and_baseline_properties() {
        let md = md_with_schema("$schema:\n  title: 'string(required)'\ntitle: hi\n");
        let baseline = baseline_from_yaml("owner: 'string(required)'");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir())).with_baseline(baseline).unwrap();
        let effective = api.effective_for(&md).unwrap().unwrap();
        assert_eq!(
            effective.origins.get("title").map(|o| o.kind),
            Some(SchemaOriginKind::Document),
        );
        assert_eq!(
            effective.origins.get("owner").map(|o| o.kind),
            Some(SchemaOriginKind::Baseline),
        );
    }

    #[test]
    fn origins_referenced_file_carries_uri() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("schema.yaml"),
            "$schema:\n  title: 'string(required)'\n",
        )
        .unwrap();
        let doc_path = dir.path().join("doc.md");
        std::fs::write(
            &doc_path,
            "---\n$schema: ./schema.yaml\ntitle: Hello\n---\nbody\n",
        )
        .unwrap();
        let md = Markdown::try_from(doc_path.as_path()).unwrap();
        let effective = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir.path()))
            .effective_for(&md)
            .unwrap()
            .unwrap();
        let origin = effective.origins.get("title").expect("title origin");
        assert_eq!(origin.kind, SchemaOriginKind::ReferencedFile);
        assert!(
            origin.file().map(|p| p.ends_with("schema.yaml")).unwrap_or(false),
            "expected the referenced file path, got {:?}",
            origin.source,
        );
    }

    #[test]
    fn dependencies_surface_import_and_example_edges() {
        // A `$schema` that pulls in a `Name@file` import and an `example(...)`
        // artifact surfaces both resolved paths on `EffectiveSchema::dependencies`
        // so a warm cache can invalidate the schema when either file changes.
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("types.yaml"), "$schema:\n  type: 'enum(a, b)'\n")
            .expect("write types");
        std::fs::write(
            dir.path().join("today-example.yaml"),
            "kind: example\ninvocation: \"{{ ctx.today }}\"\nreturns: \"2024-12-25\"\ndescription: d\n",
        )
        .expect("write example");
        let md = prompt_with_source(
            dir.path(),
            "$schema:\n  value: type@./types.yaml\n  today: \"date(example(./today-example.yaml))\"\nvalue: a\n",
        );
        let effective = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir.path()))
            .effective_for(&md)
            .unwrap()
            .unwrap();
        let deps = effective.dependencies();
        assert!(
            deps.iter().any(|p| p.ends_with("types.yaml")),
            "import edge missing: {deps:?}",
        );
        assert!(
            deps.iter().any(|p| p.ends_with("today-example.yaml")),
            "example edge missing: {deps:?}",
        );
        // The union is sorted and deduplicated.
        let mut expected = deps.to_vec();
        expected.sort();
        expected.dedup();
        assert_eq!(deps, expected.as_slice());
    }

    #[test]
    fn dependencies_surface_referenced_schema_file() {
        // A `$schema: ./schema.yaml` document depends on that file's content —
        // editing the referenced schema's own type must invalidate a warm cache,
        // so the resolved file surfaces on `EffectiveSchema::dependencies`.
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("schema.yaml"),
            "$schema:\n  title: 'string(required)'\n",
        )
        .expect("write schema");
        let md = prompt_with_source(dir.path(), "$schema: ./schema.yaml\ntitle: hi\n");
        let effective = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir.path()))
            .effective_for(&md)
            .unwrap()
            .unwrap();
        let deps = effective.dependencies();
        assert!(
            deps.iter().any(|p| p.ends_with("schema.yaml")),
            "referenced schema file missing: {deps:?}",
        );
    }

    #[test]
    #[serial_test::serial(darkmatter_file_cwd)]
    fn schema_union_reuses_snapshot_environment_for_nested_source() {
        let request = tempfile::tempdir().expect("request tempdir");
        let nested = request.path().join("nested");
        std::fs::create_dir_all(&nested).expect("create nested source directory");
        let schema = request.path().join("captured-schema.yaml");
        std::fs::write(&schema, "$schema:\n  title: 'string(required)'\n")
            .expect("write schema");
        let ambient = tempfile::tempdir().expect("ambient tempdir");
        let prior = std::env::var_os("DARKMATTER_SCHEMA_ROOT");
        let mut env = std::collections::HashMap::new();
        env.insert(
            "DARKMATTER_SCHEMA_ROOT".to_string(),
            request.path().display().to_string(),
        );
        let snapshot = biscuit_file::FileResolutionContext::new(request.path()).with_env(env);
        let content = "---\n$schema:\n  - '{{DARKMATTER_SCHEMA_ROOT}}/captured-schema.yaml'\ntitle: captured\n---\nbody\n";
        let md: Markdown = content.into();
        let md = md.with_source(crate::markdown::compose::ComposeSource::File(
            nested.join("child.md"),
        ));

        // SAFETY: this test is serialized while mutating process-global state.
        unsafe { std::env::set_var("DARKMATTER_SCHEMA_ROOT", ambient.path()) };
        let effective = DarkmatterSchemas::new(snapshot)
            .effective_for(&md);
        match prior {
            Some(value) => unsafe { std::env::set_var("DARKMATTER_SCHEMA_ROOT", value) },
            None => unsafe { std::env::remove_var("DARKMATTER_SCHEMA_ROOT") },
        }

        let effective = effective.unwrap().expect("effective schema");
        assert!(
            effective
                .dependencies()
                .iter()
                .any(|path| path.ends_with("captured-schema.yaml")),
            "schema dependency missing: {:?}",
            effective.dependencies(),
        );
    }

    #[test]
    fn dependencies_empty_without_imports_or_examples() {
        // The no-dependency fast path: a plain inline `$schema` records no edges.
        let md = md_with_schema("$schema:\n  title: 'string(required)'\ntitle: hi\n");
        let effective = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .effective_for(&md)
            .unwrap()
            .unwrap();
        assert!(effective.dependencies().is_empty());
    }
}

/// Phase 4 — effective-schema assembly integration tests.
///
/// These tests exercise the full [`DarkmatterSchemas::effective_for`] assembly
/// with trigger schemas: precedence (baseline → triggers → document),
/// shadowing-before-matching, non-mergeable payload rejection, envelope/payload
/// cycle detection, origin attribution, and complete dependency collection.
#[cfg(test)]
mod phase4_trigger_assembly {
    use super::*;
    use simplified_schema::{Constraint, SchemaOriginKind};
    use crate::markdown::Markdown;
    use std::fs;
    use tempfile::TempDir;

    /// Extracts the error from a `Result<Option<EffectiveSchema>, _>` without
    /// requiring `EffectiveSchema: Debug`.
    fn unwrap_effective_err(
        result: Result<Option<EffectiveSchema>, SchemaError>,
    ) -> SchemaError {
        match result {
            Err(e) => e,
            Ok(_) => panic!("expected an error but got Ok"),
        }
    }

    /// The hermetic context of a document in `doc_dir` of repository `root`:
    /// no home directory and no environment, so no user-level schema root.
    /// A document under `{root}/pkg` belongs to the package `{root}/pkg`.
    fn doc_context(root: &Path, doc_path: &Path) -> biscuit_file::FileResolutionContext {
        let doc_dir = doc_path.parent().unwrap();
        let context = biscuit_file::FileResolutionContext::from_snapshot(
            doc_dir,
            None,
            std::collections::HashMap::new(),
        )
        .with_repository_root(root);
        if doc_path.starts_with(root.join("pkg")) {
            context.with_package_root(root.join("pkg"))
        } else {
            context
        }
    }

    fn repo_fixture() -> TempDir {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        dir
    }

    fn write(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    /// Loads a Markdown document from a file path so it carries a real
    /// `ComposeSource::File` (needed for trigger path normalization).
    fn md_from_file(path: &Path) -> Markdown {
        Markdown::try_from(path).unwrap()
    }

    /// A Claudine-shaped trigger: activates on `prompt: string(required)`,
    /// layers a payload declaring `model: string(required)`.
    const CLAUDINE_TRIGGER: &str = "kind: schema-trigger\n\
        match:\n  prompt: string(required)\n\
        $schema: claudine.yaml\n";
    const CLAUDINE_PAYLOAD: &str = "$schema:\n  model: 'string(required)'\n";

    // ── Precedence: baseline → triggers → document ──────────────────────

    #[test]
    fn trigger_layers_between_baseline_and_document() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        // Document matches the trigger (`prompt` present) and has its own
        // `$schema` declaring `title`.
        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             $schema:\n  title: 'string(required)'\n\
             prompt: hello\n\
             ---\nbody\n",
        );

        let baseline = SchemaRoot::Single(SchemaShape {
            properties: {
                let mut m = indexmap::IndexMap::new();
                m.insert(
                    "owner".into(),
                    PropertyDef::Single(PropertyAtom {
                        ty: TypeExpr::Primitive(SimplifiedType::String),
                        is_array: false,
                        constraints: vec![],
                        array_constraints: vec![],
                        description: None,
                    }),
                );
                m
            },
            ..Default::default()
        });
        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_baseline(baseline)
            .unwrap()
            .with_trigger_discovery()
            .unwrap();

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        let props = effective.json_schema["properties"].as_object().unwrap();
        // Baseline property present.
        assert!(props.contains_key("owner"), "baseline `owner` must survive: {props:?}");
        // Trigger payload property present.
        assert!(props.contains_key("model"), "trigger `model` must be layered: {props:?}");
        // Document schema property present.
        assert!(props.contains_key("title"), "document `title` must be present: {props:?}");
    }

    #[test]
    fn document_schema_wins_over_trigger_on_conflict() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        // Payload declares `title` as a number.
        write(
            &root.join("schemas/claudine.yaml"),
            "$schema:\n  title: 'number(required)'\n",
        );

        let doc_path = root.join("doc.md");
        // Document also declares `title` (as string) — document wins.
        write(
            &doc_path,
            "---\n\
             $schema:\n  title: 'string(required)'\n\
             prompt: hello\n\
             title: hello\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        // Document's `title` (string) wins over trigger's `title` (number).
        let title = &effective.json_schema["properties"]["title"];
        // The document made `title` a required string; the trigger's number
        // definition is fully replaced.
        assert!(
            title.get("anyOf").is_some() || title.get("type").is_some(),
            "document `title` must override trigger: {title}"
        );
        // Validating with a string title should pass.
        let report = api.validate(&md_from_file(&doc_path)).unwrap();
        assert!(report.valid, "string title should validate against document-wins schema: {:?}", report.problems);
    }

    #[test]
    fn trigger_activates_and_merges_without_document_schema() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        // Document matches the trigger but has no `$schema` of its own.
        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             prompt: hello\n\
             model: gpt-4\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        let props = effective.json_schema["properties"].as_object().unwrap();
        assert!(
            props.contains_key("model"),
            "trigger payload `model` must be present even without document $schema"
        );
    }

    #[test]
    fn trigger_does_not_activate_on_non_matching_document() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        // Document does NOT have `prompt` — trigger does not activate.
        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             title: hello\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        // No $schema, no matching trigger → None.
        let effective = api.effective_for(&md_from_file(&doc_path)).unwrap();
        assert!(effective.is_none(), "non-matching document should yield no effective schema");
    }

    // ── Shadowing before matching ───────────────────────────────────────

    #[test]
    fn shadowing_applied_before_matching() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("pkg/schemas")).unwrap();
        fs::create_dir_all(root.join("schemas")).unwrap();

        // Near root: matches on `prompt`.
        write(
            &root.join("pkg/schemas/claudine.trigger.yaml"),
            CLAUDINE_TRIGGER,
        );
        write(&root.join("pkg/schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        // Far root (shadowed): matches on `title` — should NEVER activate.
        write(
            &root.join("schemas/claudine.trigger.yaml"),
            "kind: schema-trigger\nmatch:\n  title: string(required)\n$schema: other.yaml\n",
        );
        write(
            &root.join("schemas/other.yaml"),
            "$schema:\n  shadowed_prop: 'string(required)'\n",
        );

        let doc_path = root.join("pkg/sub/doc.md");
        write(
            &doc_path,
            "---\n\
             prompt: hello\n\
             model: gpt-4\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        let props = effective.json_schema["properties"].as_object().unwrap();
        assert!(
            props.contains_key("model"),
            "near trigger payload must activate: {props:?}"
        );
        assert!(
            !props.contains_key("shadowed_prop"),
            "shadowed far trigger must NOT activate: {props:?}"
        );
    }

    // ── Non-mergeable payload rejection ─────────────────────────────────

    /// The one finding of discovery for `doc_path`, whose trigger file is
    /// `name`; discovery itself succeeds.
    fn only_finding(root: &Path, doc_path: &Path, name: &str) -> (DarkmatterSchemas, library_triggers::InvalidTriggerFinding) {
        let api = DarkmatterSchemas::new(doc_context(root, doc_path))
            .with_trigger_discovery()
            .expect("an invalid trigger never fails discovery");
        let findings: Vec<_> = api.discovery_findings().iter().filter(|finding| {
            finding.source().file_name() == Some(name)
        }).cloned().collect();
        let [finding] = findings.as_slice() else {
            panic!("one finding for {name} expected: {:?}", api.discovery_findings());
        };
        assert!(
            api.trigger_registry().unwrap().triggers.iter().all(|trigger| trigger.source.file_name() != Some(name)),
            "{name} must not be installed"
        );
        let finding = finding.clone();
        (api, finding)
    }

    #[test]
    fn non_mergeable_root_union_payload_rejected() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(
            &root.join("schemas/bad.trigger.yaml"),
            "kind: schema-trigger\n\
             match:\n  prompt: string(required)\n\
             $schema:\n  - a: string(required)\n  - b: string(required)\n",
        );

        let doc_path = root.join("doc.md");
        write(&doc_path, "---\nprompt: hello\n---\nbody\n");

        let (_, finding) = only_finding(root, &doc_path, "bad.trigger.yaml");
        assert!(
            matches!(finding.cause(), SchemaError::TriggerPayloadNotMergeable { .. }),
            "root union payload must be rejected at scan time: {finding:?}"
        );
    }

    // ── Envelope + payload resolve without self-reference ───────────────

    #[test]
    fn claudine_shaped_fixture_resolves_cleanly() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             prompt: hello\n\
             model: gpt-4\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        let report = api.validate(&md_from_file(&doc_path)).unwrap();
        assert!(
            report.valid,
            "claudine-shaped fixture must validate: {:?}",
            report.problems
        );
    }

    // ── Direct and indirect cycles ──────────────────────────────────────

    #[test]
    fn direct_payload_self_reference_cycle_fails() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(
            &root.join("schemas/self.trigger.yaml"),
            "kind: schema-trigger\n\
             match:\n  prompt: string(required)\n\
             $schema: self.trigger.yaml\n",
        );

        let doc_path = root.join("doc.md");
        write(&doc_path, "---\nprompt: hello\n---\nbody\n");

        let (_, finding) = only_finding(root, &doc_path, "self.trigger.yaml");
        assert!(
            matches!(finding.cause(), SchemaError::TriggerPayloadCycle { .. }),
            "self-referencing payload must be skipped at scan time: {finding:?}"
        );
    }

    #[test]
    fn payload_referencing_another_trigger_fails() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        // a.trigger.yaml's payload references b.trigger.yaml (a trigger file).
        write(
            &root.join("schemas/a.trigger.yaml"),
            "kind: schema-trigger\n\
             match:\n  prompt: string(required)\n\
             $schema: b.trigger.yaml\n",
        );
        write(
            &root.join("schemas/b.trigger.yaml"),
            CLAUDINE_TRIGGER,
        );
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        let doc_path = root.join("doc.md");
        write(&doc_path, "---\nprompt: hello\n---\nbody\n");

        let (api, finding) = only_finding(root, &doc_path, "a.trigger.yaml");
        assert!(
            matches!(finding.cause(), SchemaError::TriggerPayloadCycle { .. }),
            "payload referencing another trigger must be skipped at scan time: {finding:?}"
        );
        // The referenced trigger is valid and still applies.
        let effective = api.effective_for(&md_from_file(&doc_path)).unwrap().unwrap();
        assert!(effective.json_schema["properties"].as_object().unwrap().contains_key("model"));
    }

    /// Discovery skipping a trigger does not make it a schema: a document
    /// `$schema` naming the same ignored envelope still fails.
    #[test]
    fn document_schema_referencing_an_ignored_trigger_file_still_fails() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(
            &root.join("schemas/memory.trigger.yaml"),
            "kind: schema-trigger\ntitle: Memory Trigger\nnotes: TODO\nmatch:\n",
        );
        let doc_path = root.join("doc.md");
        write(&doc_path, "---\n$schema: ./schemas/memory.trigger.yaml\n---\nbody\n");

        let (api, _) = only_finding(root, &doc_path, "memory.trigger.yaml");
        let error = api.validate(&md_from_file(&doc_path)).expect_err("an authored trigger reference fails");
        assert!(
            matches!(error, SchemaError::TriggerSchemaReferenced { .. }),
            "{error:?}"
        );
    }

    // ── Document $schema referencing a trigger file ─────────────────────

    #[test]
    fn document_schema_referencing_trigger_file_fails() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        // Document directly references the trigger envelope as its $schema.
        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             $schema: ./schemas/claudine.trigger.yaml\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        let err = unwrap_effective_err(api.effective_for(&md_from_file(&doc_path)));
        // The refusal keeps the declaration that wrote the reference: the
        // document's `$schema` value.
        assert_eq!(
            err.reference_site().map(|site| site.path.clone()),
            Some(simplified_schema::SchemaSourcePath::root()),
            "{err:?}"
        );
        match err {
            SchemaError::TriggerSchemaReferenced { suggestion, .. } => {
                assert!(
                    suggestion.contains("claudine.yaml"),
                    "error should suggest the payload: {suggestion}"
                );
            }
            other => panic!("expected TriggerSchemaReferenced, got {other:?}"),
        }
    }

    // ── Origin attribution ──────────────────────────────────────────────

    #[test]
    fn origins_attribute_trigger_properties() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             $schema:\n  title: 'string(required)'\n\
             prompt: hello\n\
             title: hi\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        // `title` came from the document $schema.
        assert_eq!(
            effective.origins.get("title").map(|o| o.kind),
            Some(SchemaOriginKind::Document),
            "title origin must be Document"
        );
        // `model` came from the trigger payload.
        let model_origin = effective.origins.get("model");
        assert!(
            model_origin.is_some(),
            "model must have an origin entry"
        );
        assert_eq!(
            model_origin.map(|o| o.kind),
            Some(SchemaOriginKind::Trigger),
            "model origin must be Trigger"
        );
        let trigger_uri = model_origin.and_then(SchemaOrigin::file);
        assert!(
            trigger_uri.is_some_and(|u| u.to_string_lossy().contains("claudine.trigger.yaml")),
            "trigger origin must point at the envelope file: {trigger_uri:?}"
        );
    }

    /// An authored `$schema` that redeclares a trigger property replaces it
    /// whole and takes over its origin, so a host that keys a policy on the
    /// winning declaration sees the document, not the trigger.
    #[test]
    fn authored_redeclaration_takes_over_a_trigger_property_origin() {
        let repo = repo_fixture();
        let root = repo.path();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n$schema:\n  model: number\nprompt: hello\nmodel: 42\n---\nbody\n",
        );
        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();
        let doc = md_from_file(&doc_path);

        let effective = api.effective_for(&doc).unwrap().unwrap();
        assert_eq!(
            effective.origins.get("model").map(|o| o.kind),
            Some(SchemaOriginKind::Document),
        );
        let report = api.validate(&doc).unwrap();
        assert!(report.valid, "the authored number type wins: {:?}", report.problems);
    }

    /// A root-union authored `$schema` receives every matching trigger layer in
    /// each arm, and each arm's keys are attributed to the layer declaring them.
    #[test]
    fn root_union_document_schema_merges_trigger_per_arm_with_arm_origins() {
        let repo = repo_fixture();
        let root = repo.path();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), "$schema:\n  model: string\n");
        let union = "$schema:\n  - title: string(required)\n  - name: string(required)\n";

        let doc_path = root.join("doc.md");
        write(&doc_path, &format!("---\n{union}prompt: hello\ntitle: hi\nmodel: [1]\n---\nbody\n"));
        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();
        let doc = md_from_file(&doc_path);

        let effective = api.effective_for(&doc).unwrap().unwrap();
        let kind = |key: &str| effective.origins.get(key).map(|origin| origin.kind);
        assert_eq!(kind("title"), Some(SchemaOriginKind::Document), "an arm's key is the document's");
        assert_eq!(kind("name"), Some(SchemaOriginKind::Document));
        assert_eq!(kind("model"), Some(SchemaOriginKind::Trigger), "the trigger's key in every arm");
        assert!(effective.json_schema.get("anyOf").is_some(), "the root stays a union");
        let report = api.validate(&doc).unwrap();
        assert!(!report.valid, "the trigger's `model: string` applies in every arm");

        write(&doc_path, &format!("---\n{union}prompt: hello\nname: n\nmodel: m\n---\nbody\n"));
        let report = api.validate(&md_from_file(&doc_path)).unwrap();
        assert!(report.valid, "a conforming value passes either arm: {:?}", report.problems);
    }

    // ── Complete dependency collection ──────────────────────────────────

    #[test]
    fn dependencies_include_trigger_envelope_and_payload() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             $schema: ./local.yaml\n\
             prompt: hello\n\
             ---\nbody\n",
        );
        write(
            &root.join("local.yaml"),
            "$schema:\n  doc_prop: 'string(required)'\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        let deps = effective.dependencies();

        // The trigger envelope file.
        let has_envelope = deps.iter().any(|d| d
            .to_string_lossy()
            .contains("claudine.trigger.yaml"));
        assert!(has_envelope, "dependencies must include the trigger envelope: {deps:?}");

        // The payload file.
        let has_payload = deps
            .iter()
            .any(|d| d.to_string_lossy().contains("claudine.yaml") && !d.to_string_lossy().contains(".trigger"));
        assert!(has_payload, "dependencies must include the payload file: {deps:?}");

        // The document's own $schema file.
        let has_doc_schema = deps
            .iter()
            .any(|d| d.to_string_lossy().contains("local.yaml"));
        assert!(has_doc_schema, "dependencies must include the document $schema: {deps:?}");
    }

    // ── with_trigger_registry (prebuilt) ────────────────────────────────

    #[test]
    fn prebuilt_registry_works() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             prompt: hello\n\
             model: gpt-4\n\
             ---\nbody\n",
        );

        // Build the registry separately (simulating DMLS per-boundary caching).
        let registry = triggers::scan(&doc_context(root, &doc_path)).unwrap();
        let api = DarkmatterSchemas::new(doc_context(root, &doc_path)).with_trigger_registry(registry);

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        let props = effective.json_schema["properties"].as_object().unwrap();
        assert!(
            props.contains_key("model"),
            "prebuilt registry must activate trigger: {props:?}"
        );
    }

    // ── new() never scans disk ──────────────────────────────────────────

    #[test]
    fn new_never_scans_disk() {
        // Even with trigger files on disk, new() + effective_for does not
        // discover them.
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             prompt: hello\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(root));
        // No trigger discovery → no effective schema (no $schema, no baseline).
        let effective = api.effective_for(&md_from_file(&doc_path)).unwrap();
        assert!(
            effective.is_none(),
            "new() must not discover triggers implicitly"
        );
    }

    // ── Bare-name resolution through trigger roots ──────────────────────

    #[test]
    fn document_schema_bare_name_resolves_via_trigger_roots() {
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        // Document uses bare-name $schema (no path) — resolves via schema roots.
        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             $schema: claudine.yaml\n\
             model: gpt-4\n\
             ---\nbody\n",
        );

        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap();

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        let props = effective.json_schema["properties"].as_object().unwrap();
        assert!(
            props.contains_key("model"),
            "bare-name $schema must resolve via trigger schema roots: {props:?}"
        );
    }

    // ── Programmatic baseline not double-applied ───────────────────────

    #[test]
    fn programmatic_baseline_not_re_applied_by_identical_trigger() {
        // The Checkpoint 4 contract: a programmatically supplied baseline
        // must not be re-applied by a trigger that resolves to the same schema.
        // The merge is idempotent on property keys, so the trigger layer wins
        // and the baseline's identical definition is replaced (not duplicated).
        let repo = repo_fixture();
        let root = repo.path();
        fs::create_dir_all(root.join("schemas")).unwrap();
        write(&root.join("schemas/claudine.trigger.yaml"), CLAUDINE_TRIGGER);
        write(&root.join("schemas/claudine.yaml"), CLAUDINE_PAYLOAD);

        let doc_path = root.join("doc.md");
        write(
            &doc_path,
            "---\n\
             prompt: hello\n\
             model: gpt-4\n\
             ---\nbody\n",
        );

        // Baseline declares the same `model` property.
        let baseline = SchemaRoot::Single(SchemaShape {
            properties: {
                let mut m = indexmap::IndexMap::new();
                m.insert(
                    "model".into(),
                    PropertyDef::Single(PropertyAtom {
                        ty: TypeExpr::Primitive(SimplifiedType::String),
                        is_array: false,
                        constraints: vec![Constraint::Required],
                        array_constraints: vec![],
                        description: None,
                    }),
                );
                m
            },
            ..Default::default()
        });
        let api = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_baseline(baseline)
            .unwrap()
            .with_trigger_discovery()
            .unwrap();

        let effective = api.effective_for(&md_from_file(&doc_path))
            .unwrap()
            .unwrap();
        let props = effective.json_schema["properties"].as_object().unwrap();
        // `model` appears once (not duplicated).
        assert!(props.contains_key("model"));
        assert_eq!(
            props.keys().filter(|k| *k == "model").count(),
            1,
            "property must not be duplicated"
        );
        // Validates — model is supplied.
        let report = api.validate(&md_from_file(&doc_path)).unwrap();
        assert!(report.valid, "expected valid: {:?}", report.problems);
    }

    // ── Editor property shape: trigger layers ───────────────────────────

    /// A repository whose `schemas/` root holds three triggers: `a` and `b`
    /// match `prompt` (in that registry order) and both declare `shared`;
    /// `c` matches only `sequence`.
    fn three_trigger_repo() -> TempDir {
        let repo = repo_fixture();
        let root = repo.path();
        let trigger = |payload: &str, key: &str| {
            format!("kind: schema-trigger\nmatch:\n  {key}: string(required)\n$schema: {payload}\n")
        };
        write(&root.join("schemas/a.trigger.yaml"), &trigger("a.yaml", "prompt"));
        write(&root.join("schemas/b.trigger.yaml"), &trigger("b.yaml", "prompt"));
        write(&root.join("schemas/c.trigger.yaml"), &trigger("c.yaml", "sequence"));
        write(
            &root.join("schemas/a.yaml"),
            "$schema:\n  alpha: 'string -> from a'\n  shared: 'number -> from a'\n",
        );
        write(
            &root.join("schemas/b.yaml"),
            "$schema:\n  beta: 'boolean -> from b'\n  shared: 'string -> from b'\n",
        );
        write(&root.join("schemas/c.yaml"), "$schema:\n  gamma: 'string -> from c'\n");
        repo
    }

    fn effective_of(root: &Path, frontmatter: &str) -> (EffectiveSchema, Value) {
        let doc_path = root.join("doc.md");
        write(&doc_path, &format!("---\n{frontmatter}---\nbody\n"));
        let md = md_from_file(&doc_path);
        let effective = DarkmatterSchemas::new(doc_context(root, &doc_path))
            .with_trigger_discovery()
            .unwrap()
            .effective_for(&md)
            .unwrap()
            .expect("an effective schema");
        (effective, frontmatter_as_json(&md))
    }

    /// `(type keyword, description)` of a single-atom primitive property.
    fn declared(shape: &SchemaShape, name: &str) -> Option<(&'static str, String)> {
        match shape.properties.get(name)? {
            PropertyDef::Single(PropertyAtom { ty: TypeExpr::Primitive(ty), description, .. }) => {
                Some((ty.as_keyword(), description.clone().unwrap_or_default()))
            }
            other => panic!("`{name}` is not a single primitive: {other:?}"),
        }
    }

    #[test]
    fn property_shape_layers_matching_triggers_in_registry_order() {
        let repo = three_trigger_repo();
        let (effective, frontmatter) = effective_of(repo.path(), "prompt: hi\n");

        let shape = effective.property_shape(&[], &frontmatter);

        assert!(effective.simplified.is_none(), "no authored `$schema`");
        assert_eq!(effective.trigger_shapes().len(), 2, "a and b match; c does not");
        assert_eq!(declared(&shape, "alpha"), Some(("string", "from a".into())));
        assert_eq!(declared(&shape, "beta"), Some(("boolean", "from b".into())));
        assert_eq!(declared(&shape, "shared"), Some(("string", "from b".into())), "the later trigger wins");
        assert!(!shape.properties.contains_key("gamma"), "a non-matching trigger contributes nothing");
        let validates = |shared: Value| effective.validate_raw(&serde_json::json!({ "prompt": "hi", "shared": shared })).valid;
        assert!(validates("x".into()) && !validates(3.into()), "validation applies the same precedence");
    }

    #[test]
    fn property_shape_lets_an_authored_redeclaration_win_per_property() {
        let repo = three_trigger_repo();
        let (effective, frontmatter) =
            effective_of(repo.path(), "$schema:\n  shared: 'boolean -> authored'\nprompt: hi\n");

        let shape = effective.property_shape(&[], &frontmatter);

        assert_eq!(declared(&shape, "shared"), Some(("boolean", "authored".into())));
        assert_eq!(declared(&shape, "alpha"), Some(("string", "from a".into())));
        assert_eq!(declared(&shape, "beta"), Some(("boolean", "from b".into())));
        let Some(SchemaRoot::Single(authored)) = &effective.simplified else {
            panic!("the authored `$schema` is a single object");
        };
        let authored_keys: Vec<&str> = authored.properties.keys().map(String::as_str).collect();
        assert_eq!(authored_keys, ["shared"], "`simplified` stays the authored declaration alone");
        let validates = |shared: Value| effective.validate_raw(&serde_json::json!({ "prompt": "hi", "shared": shared })).valid;
        assert!(validates(true.into()) && !validates("x".into()), "validation applies the same precedence");
    }

    #[test]
    fn property_shape_puts_triggers_over_the_base_and_extension_layers() {
        let repo = three_trigger_repo();
        let (effective, frontmatter) = effective_of(repo.path(), "prompt: hi\n");
        let SchemaRoot::Single(extension) =
            simplified::parse_yaml_schema(
                &serde_yaml_ng::from_str("alpha: 'number -> extension'\ndelta: 'string -> extension'\n").unwrap(),
            )
            .unwrap()
        else {
            panic!("a single-object extension");
        };
        let SchemaRoot::Single(base) = darkmatter_base_schema() else {
            panic!("the base is a single object");
        };

        let shape = effective.property_shape(&[extension], &frontmatter);

        assert_eq!(declared(&shape, "alpha"), Some(("string", "from a".into())), "trigger over extension");
        assert_eq!(declared(&shape, "delta"), Some(("string", "extension".into())));
        for name in base.properties.keys() {
            assert!(shape.properties.contains_key(name), "base property `{name}` kept");
        }
        assert!(!shape.properties.contains_key("gamma"));
    }
}
