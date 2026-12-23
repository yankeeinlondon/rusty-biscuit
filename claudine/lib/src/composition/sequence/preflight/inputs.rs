//! Discovery of a sequence's document inputs, before its graph is frozen.
//!
//! A sequence's caller inputs are declared by every whole document that owns
//! a step list: the invoked root, a whole document the root's `sequence:`
//! references, and a whole document a nested `sequence:` task references
//! (inline, inside a group leg, or inside a `kind: task` file). Each owner's
//! root `$schema` is its document schema, so each one's required properties
//! join one collection pass, even an owner with no steps or no prompt tasks.
//! [`discover_sequence_inputs`] walks the authored structure once to find
//! them, together with every prompt document a task references, and prepares
//! each owner's values passively: no lifecycle action, shell, provider, or
//! approval runs.
//!
//! An inline container's `$schema` is a check on the values it sees at its
//! turn, not a declaration of caller inputs, and `$state` types step data;
//! neither joins the inventory. An inline container is recorded only so a
//! caller can tell it apart from an owning document.
//!
//! The walk shares the graph [`Loader`]'s reference resolution, cycle
//! detection, and parsed-document cache rather than loading files itself.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use darkmatter::markdown::compose::ComposeContext;
use serde_json::{Map, Value};

use super::super::grammar::{self, SequenceReference, SequenceSourceSpec};
use super::super::model::{ExecutableField, SequencePlan};
use super::super::{declarations, formal, reserved, source as source_resolution};
use super::{
    Loader, expect_kind, expect_object, expect_reference, option_map, parse_task_object, property_child,
    select_catalog_group, split_catalog_reference,
};
use crate::composition::error::{CompositionError, SequenceMissingPropertiesEntry, SequenceMissingSubject};
use crate::composition::prepare::PrepareOptions;
use crate::composition::types::{CallerInputLayers, CompositionMode, ResolvedCompositionSource};
use crate::invocation_context::{InvocationContext, SourceContext};

/// How an owner was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputOwnerRole {
    /// The invoked sequence document.
    Root,
    /// The whole document the root's `sequence:` references.
    RootReference,
    /// A whole document a nested `sequence:` task references.
    Nested,
}

/// A whole sequence document that owns a step list, and its inputs.
#[derive(Debug, Clone)]
pub struct InputOwner {
    /// How the owner was reached.
    pub role: InputOwnerRole,
    /// The owning document.
    pub path: PathBuf,
    /// The file holding the reference that reached the owner; `None` for the
    /// root.
    pub referenced_from: Option<PathBuf>,
    /// The reference's container property path in [`Self::referenced_from`]
    /// (`sequence`, `sequence[1].sequence`); empty for the root.
    pub property: String,
    /// The document's missing required inputs, as a document entry of the
    /// combined report; `None` when it has none.
    pub missing: Option<SequenceMissingPropertiesEntry>,
    /// The document's prepared values (its own properties under the caller's
    /// setters, coerced and defaulted, verdict withheld), which its
    /// `template:` reads. The caller's setters and their recorded origins are
    /// not changed by preparing them, and a caller file value among them
    /// keeps its caller's origin.
    pub values: Arc<super::super::document::OwnerValues>,
    layers: Option<CallerInputLayers>,
    /// The document's own frontmatter, as authored.
    authored: Map<String, Value>,
}

/// A prompt document a task references, with the context it was reached in.
#[derive(Debug, Clone, PartialEq)]
pub struct InputPrompt {
    /// The prompt document.
    pub path: PathBuf,
    /// The file that authored the `prompt:` task.
    pub source_path: PathBuf,
    /// The task's property path in that file.
    pub property: String,
    /// Index in [`SequenceInputInventory::owners`] of the nearest owner.
    pub owner: usize,
    /// The task's `with:` values, as authored.
    pub with: Map<String, Value>,
}

/// An inline nested `sequence:` task: a container that owns no document
/// inputs, whose `$schema` (when present) is checked at its turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineContainer {
    /// The file that authored the container.
    pub source_path: PathBuf,
    /// The container task's property path in that file.
    pub property: String,
    /// Index in [`SequenceInputInventory::owners`] of the enclosing owner.
    pub owner: usize,
    /// Whether the container declares a check-only `$schema`.
    pub checks: bool,
}

/// An executable reference that reads a template while its owner is missing
/// inputs: it is resolved once those inputs are supplied, and reported only
/// through that owner's missing entry until then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingReference {
    /// Index in [`SequenceInputInventory::owners`] of the owner missing inputs.
    pub owner: usize,
    /// The file that authored the reference.
    pub source_path: PathBuf,
    /// The executable's property path (`sequence[0].prompt`).
    pub property: String,
    /// The reference as authored, or the `template:` default that fills it.
    pub reference: String,
}

/// One refusal of an owner's preparation, under
/// [`InputDiscoveryOptions::leaving_verdicts`]. A recovering check can also
/// retain an independent stored-value schema refusal for that owner.
#[derive(Debug)]
pub struct FailedOwner {
    /// Index in [`SequenceInputInventory::owners`].
    pub owner: usize,
    /// The preparation or schema failure.
    pub error: CompositionError,
}

/// Everything input collection needs to know before the graph is frozen, in
/// first-encounter order.
#[derive(Debug, Default)]
pub struct SequenceInputInventory {
    /// Every owning document; the root is first.
    pub owners: Vec<InputOwner>,
    /// Every distinct prompt reference (document plus `with:`).
    pub prompts: Vec<InputPrompt>,
    /// Every inline container.
    pub inline_containers: Vec<InlineContainer>,
    /// References left pending by an owner's missing inputs.
    pub pending: Vec<PendingReference>,
    /// The owners whose own preparation failed for a reason other than a
    /// missing input, under [`InputDiscoveryOptions::leaving_verdicts`];
    /// their values were then read as authored.
    pub failed_owners: Vec<FailedOwner>,
    /// The parses discovery made, which the graph walk that follows reuses
    /// ([`super::build_preflight_graph_after_discovery`]).
    pub(crate) sources: super::NestedSources,
}

impl SequenceInputInventory {
    /// Every owner's missing-input entry, in discovery order.
    #[must_use]
    pub fn missing_entries(&self) -> Vec<SequenceMissingPropertiesEntry> {
        self.owners.iter().filter_map(|owner| owner.missing.clone()).collect()
    }

    /// The combined report of the owners' missing inputs, when any owner is
    /// missing one.
    #[must_use]
    pub fn missing_error(&self) -> Option<CompositionError> {
        let failures = self.missing_entries();
        (!failures.is_empty()).then(|| CompositionError::SequenceMissingProperties {
            failure_count: failures.len(),
            failures,
            // The combined report belongs to the root, the first owner.
            site: Box::new(self.owners.first().map_or_else(crate::composition::SequenceSite::unlocated, |root| {
                crate::composition::SequenceSite::file(&root.path)
            })),
        })
    }
}

/// The invocation inputs discovery prepares owners under.
#[derive(Clone, Copy)]
pub struct InputDiscoveryOptions<'a> {
    file_resolution_context: &'a biscuit_file::FileResolutionContext,
    compose_context: &'a ComposeContext,
    caller_layers: Option<&'a CallerInputLayers>,
    invocation: Option<(&'a InvocationContext, &'a SourceContext)>,
    leave_verdicts: bool,
    recover: bool,
    prompt_memo: Option<&'a super::PromptMemo>,
    slot_session: Option<&'a Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
}

impl<'a> InputDiscoveryOptions<'a> {
    /// Discover through `file_resolution_context`, preparing owners against
    /// the invocation's captured `compose_context`, with no caller input.
    #[must_use]
    pub fn new(
        file_resolution_context: &'a biscuit_file::FileResolutionContext,
        compose_context: &'a ComposeContext,
    ) -> Self {
        Self {
            file_resolution_context, compose_context, caller_layers: None, invocation: None, leave_verdicts: false,
            recover: false, prompt_memo: None, slot_session: None,
        }
    }

    /// Resolve every reference from the repository context of the document
    /// that authored it, as the graph walk does: `source_context` is the
    /// invoked document's, derived from `invocation`.
    #[must_use]
    pub fn with_invocation(mut self, invocation: &'a InvocationContext, source_context: &'a SourceContext) -> Self {
        self.invocation = Some((invocation, source_context));
        self
    }

    /// Record a failure of an owner's own preparation, other than a missing
    /// input, instead of failing discovery
    /// ([`SequenceInputInventory::failed_owners`]), reading that owner's
    /// values as authored. A caller that reports other checks first (the
    /// graph's structure, provider selection) discovers again without this
    /// to report the failure in its turn.
    #[must_use]
    pub fn leaving_verdicts(mut self) -> Self {
        self.leave_verdicts = true;
        self
    }

    /// Skip a task or group leg whose reading fails, and go on with its
    /// siblings, instead of failing discovery: for a check, whose graph walk
    /// reports the failure at its authored site
    /// ([`super::check_sequence_tree`]). A refused list or declaration
    /// leaves the independently prepared owner in the inventory.
    #[must_use]
    pub fn recovering(mut self) -> Self {
        self.recover = true;
        self
    }

    /// Read each prompt document through `memo`, which a check shares with
    /// its other passes, so a prompt is read once per check.
    #[must_use]
    pub(crate) fn with_prompt_memo(mut self, memo: &'a super::PromptMemo) -> Self {
        self.prompt_memo = Some(memo);
        self
    }

    /// Resolve every list declaration's schema slots through the run's
    /// `session`, which the inventory's sources keep for the graph walk
    /// ([`super::build_preflight_graph_after_discovery`]) and each nested
    /// reread.
    #[must_use]
    pub fn with_slot_session(mut self, session: &'a Arc<darkmatter::markdown::schemas::slots::SlotSession>) -> Self {
        self.slot_session = Some(session);
        self
    }

    /// Prepare every owner under the invocation's caller inputs.
    #[must_use]
    pub fn with_caller_layers(mut self, layers: &'a CallerInputLayers) -> Self {
        self.caller_layers = Some(layers);
        self
    }
}

/// Inventory the document inputs of the sequence `source`.
///
/// The walk follows the authored structure: the root's list (or the whole
/// document its `sequence:` references), nested sequence tasks, group legs
/// (inline, file, or catalog entry), and `kind: task` files. A `template:`
/// default is merged into an item before its executable is read. A
/// reference that reads a template while its owner is missing an input is
/// left [pending](PendingReference). References whose values are known only
/// at the task's turn are deferred. Discovery continues past an owner's
/// missing inputs so independent owners report theirs in the same pass.
///
/// Declaration syntax and placement are judged as the walk reads them, behind
/// a false `when:` too.
///
/// ## Errors
///
/// A malformed declaration or task, an unresolvable reference that reads no
/// pending input, a cycle, and an owner's preparation failure other than a
/// missing input (an invalid supplied value, an unloadable schema).
pub fn discover_sequence_inputs(
    source: &ResolvedCompositionSource,
    options: InputDiscoveryOptions<'_>,
) -> Result<SequenceInputInventory, CompositionError> {
    discover_inputs(source, options, RootDiscovery::Walk)
}

/// The check already knows whether the task list can be walked. A loaded
/// whole-document reference is still an input owner when its list failed.
#[derive(Clone, Copy)]
pub(super) enum RootDiscovery<'a> {
    Walk,
    OwnersOnly(Option<&'a ResolvedCompositionSource>),
}

pub(super) fn discover_inputs(
    source: &ResolvedCompositionSource,
    options: InputDiscoveryOptions<'_>,
    root_discovery: RootDiscovery<'_>,
) -> Result<SequenceInputInventory, CompositionError> {
    let mut loader = match options.invocation {
        Some((invocation, source_context)) => {
            Loader::new_with_invocation(source, options.compose_context.clone(), invocation, source_context.clone())
        }
        None => Loader::new(source, options.compose_context.clone(), options.file_resolution_context.clone()),
    };
    if let Some(Value::Object(setters)) = options.caller_layers.and_then(|layers| layers.set_overrides.as_ref()) {
        loader.caller_setters = setters.clone();
    }
    loader.prompt_memo = options.prompt_memo.cloned();
    loader.graph.nested_sources.slot_session = options.slot_session.cloned();
    let root_path = source.resolved_path.clone();
    loader.ancestry.push((loader.source_path.clone(), None));
    let mut discovery = Discovery { loader, options, inventory: SequenceInputInventory::default() };
    discovery.inventory.sources = discovery.loader.graph.nested_sources.clone();
    let root = discovery.push_owner(source, InputOwnerRole::Root, None, String::new(), None)?;
    match root_discovery {
        RootDiscovery::OwnersOnly(referenced) => {
            if let Some(referenced) = referenced {
                let scope = Scope { owner: root, template: None, values: Arc::clone(&discovery.inventory.owners[root].values), layers: None, isolation: None };
                let layers = discovery.call_layers(&root_path, &scope, &Map::new())?;
                discovery.push_owner(referenced, InputOwnerRole::RootReference, Some(root_path), "sequence".into(), Some(layers))?;
            }
            return Ok(discovery.inventory);
        }
        RootDiscovery::Walk => {}
    }
    let authored: Map<String, Value> = source.markdown.frontmatter().as_map().iter()
        .map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value)))
        .collect();
    let Some(sequence) = authored.get("sequence") else {
        return Ok(discovery.inventory);
    };
    discovery.recovered(grammar::validate_sequence_root(&authored, &root_path))?;
    let Some(spec) = discovery.recovered(grammar::classify_source(sequence)
        .map_err(|error| error.locate_sequence(&root_path, "sequence", None)))?
    else {
        return Ok(discovery.inventory);
    };
    match spec {
        SequenceSourceSpec::Inline(_) if super::super::data::is_markdown(&root_path) => {}
        SequenceSourceSpec::Inline(items) => {
            let Some(keys) = discovery.recovered(formal::formal_keys(&authored, &root_path))? else {
                return Ok(discovery.inventory);
            };
            let scope = Scope { owner: root, template: keys.template, values: Arc::clone(&discovery.inventory.owners[root].values), layers: None, isolation: None };
            discovery.walk_owner_list(&items, &root_path, "sequence", &scope)?;
        }
        SequenceSourceSpec::Reference(reference) => {
            let scope = Scope { owner: root, template: None, values: Arc::clone(&discovery.inventory.owners[root].values), layers: None, isolation: None };
            let walked = discovery.walk_reference(&reference, &root_path, "sequence", &scope, InputOwnerRole::RootReference, &Map::new());
            discovery.recovered(walked)?;
        }
        // A dynamic source has no authored rows until it runs.
        SequenceSourceSpec::Expression(_) | SequenceSourceSpec::Shell(_) => {}
    }
    Ok(discovery.inventory)
}

/// The owner and template a list's items are read under.
struct Scope<'s> {
    owner: usize,
    template: Option<&'s Map<String, Value>>,
    values: Arc<super::super::document::OwnerValues>,
    layers: Option<Arc<CallerInputLayers>>,
    isolation: Option<Arc<std::collections::BTreeSet<String>>>,
}

impl Scope<'_> {
    /// The scope's values with the files their preparation selected, so a
    /// target or `with:` template reads the same file the run will.
    fn bound_values(&self) -> darkmatter::markdown::compose::SharedFrontmatter {
        darkmatter::markdown::compose::SharedFrontmatter::from(self.values.values.clone())
            .with_bindings(self.values.file_values.clone())
    }
}

struct Discovery<'a> {
    loader: Loader<'a>,
    options: InputDiscoveryOptions<'a>,
    inventory: SequenceInputInventory,
}

/// An item's executable, as discovery reads it.
enum Executable {
    Found(ExecutableField, Value),
    /// Filled by a `template:` expression its owner cannot evaluate yet.
    Pending(ExecutableField, String),
    None,
}

impl Discovery<'_> {
    /// The options an owner is prepared under, resolving from the caller's
    /// context; [`Self::push_owner`] swaps in a non-root owner's own.
    fn options_for(&self, defer: bool) -> PrepareOptions {
        let mut prepare = PrepareOptions::new(self.options.file_resolution_context.clone());
        if let Some(layers) = self.options.caller_layers {
            // `apply_to` installs the layers' (launch) context; the root's
            // own values still resolve from the caller's context.
            prepare = layers.apply_to(prepare).resolving_document_from(self.options.file_resolution_context.clone());
        }
        prepare.prepared_context = Some(self.options.compose_context.clone());
        prepare.defer_schema_verdict = defer;
        prepare
    }

    /// Prepare `source`'s values and record it as an owner.
    ///
    /// A nested or referenced owner's authored values resolve from its own
    /// document, through the context the graph derives for it
    /// ([`Loader::source_context_for`]); the root's from the caller's context,
    /// which is its own.
    fn push_owner(
        &mut self, source: &ResolvedCompositionSource, role: InputOwnerRole,
        referenced_from: Option<PathBuf>, property: String, layers: Option<CallerInputLayers>,
    ) -> Result<usize, CompositionError> {
        let document = match role {
            InputOwnerRole::Root => None,
            InputOwnerRole::RootReference | InputOwnerRole::Nested => self.loader.source_context_for(&source.resolved_path)
                .map(|context| context.file_resolution_context().clone()),
        };
        let options_for = |defer| {
            // The caller's values keep their recorded origins either way.
            let mut options = self.options_for(defer);
            if let Some(layers) = &layers {
                options = layers.apply_to(options);
            }
            if let Some(document) = &document {
                options = options.resolving_document_from(document.clone());
            }
            options
        };
        let prepare = |defer| {
            super::super::document::prepare_sequence_document_values(source, options_for(defer), CompositionMode::ChainedDocument)
        };
        let (values, missing) = match prepare(false) {
            Ok(prepared) => (prepared.into(), None),
            Err(CompositionError::MissingProperties { source_path, missing, frontmatter_description, pointer_paths }) => {
                // The values the rest of discovery reads: everything but the
                // missing inputs, converted as the verdict would convert them.
                let values = prepare(true)?.into();
                let entry = SequenceMissingPropertiesEntry {
                    subject: SequenceMissingSubject::Document { property: property.clone() },
                    source_path, missing, frontmatter_description, pointer_paths,
                };
                (values, Some(entry))
            }
            Err(error) if self.options.leave_verdicts => {
                let owner = self.inventory.owners.len();
                // The values pass may stop before it judges the schema.
                // Its separate stored-value verdict can still prove an
                // invalid literal beside a retired read or failed expression.
                let independent = (self.options.recover && !matches!(&error, CompositionError::SchemaValidation { .. }))
                    .then(|| self.check_stored_owner(source, &options_for(false)).err())
                    .flatten();
                self.inventory.failed_owners.push(FailedOwner { owner, error });
                let missing = match independent {
                    Some(error @ CompositionError::SchemaValidation { .. }) => {
                        self.inventory.failed_owners.push(FailedOwner { owner, error });
                        None
                    }
                    Some(CompositionError::MissingProperties { source_path, missing, frontmatter_description, pointer_paths }) => {
                        Some(SequenceMissingPropertiesEntry {
                            subject: SequenceMissingSubject::Document { property: property.clone() },
                            source_path, missing, frontmatter_description, pointer_paths,
                        })
                    }
                    _ => None,
                };
                let authored = source.markdown.frontmatter().as_map().iter()
                    .map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value)))
                    .collect();
                (super::super::document::OwnerValues::authored(authored), missing)
            }
            Err(other) => return Err(other),
        };
        self.inventory.owners.push(InputOwner {
            role, path: source.resolved_path.clone(), referenced_from, property, missing, values: Arc::new(values), layers,
            authored: source.markdown.frontmatter().as_map().iter()
                .map(|(key, value)| (key.clone(), value.clone())).collect(),
        });
        Ok(self.inventory.owners.len() - 1)
    }

    fn check_stored_owner(
        &self,
        source: &ResolvedCompositionSource,
        options: &PrepareOptions,
    ) -> Result<(), CompositionError> {
        use crate::composition;

        let slots = composition::passive_scope::current().map(|session| {
            composition::passive_slot_session(self.loader.invocation, &options.file_resolution_context, session.observations())
        }).transpose()?;
        composition::pre_validate_layered_for_mode(
            &composition::resolve::composition_view(source),
            &options.layered_overrides(),
            options.inherited.as_ref(),
            options.file_ref_fallback_dir.as_deref(),
            &options.file_resolution_context,
            composition::SchemaUse::Container,
            &options.trigger_findings(),
            slots.as_ref(),
        ).map(|_| ())
    }

    fn owner_missing(&self, owner: usize) -> bool {
        self.inventory.owners[owner].missing.is_some()
    }

    /// Walk the items of an owner's own `sequence:` list. Each item's grammar
    /// is judged here, which judges every inline list nested in it too.
    /// The items' references resolve from `declaring_path`.
    fn walk_owner_list(
        &mut self, items: &[Value], declaring_path: &Path, list_property: &str, scope: &Scope<'_>,
    ) -> Result<(), CompositionError> {
        let mut readable = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            if let Value::Object(map) = item {
                let judged = grammar::validate_task_grammar(map, declaring_path, &format!("{list_property}[{index}]"));
                if self.recovered(judged)?.is_none() {
                    // Kept as a placeholder so later items keep their positions.
                    readable.push(Value::Null);
                    continue;
                }
            }
            readable.push(item.clone());
        }
        self.walk_items(&readable, declaring_path, declaring_path, list_property, scope)
    }

    /// `result`, or `Ok(None)` for a failure a recovering discovery skips.
    fn recovered<T>(&self, result: Result<T, CompositionError>) -> Result<Option<T>, CompositionError> {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(_) if self.options.recover => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn walk_items(
        &mut self, items: &[Value], declaring_path: &Path, origin: &Path, list_property: &str, scope: &Scope<'_>,
    ) -> Result<(), CompositionError> {
        for (index, item) in items.iter().enumerate() {
            let property = format!("{list_property}[{index}]");
            let shorthand;
            let map = match item {
                Value::Object(map) => map,
                Value::String(name) if scope.template.is_some() => {
                    shorthand = Map::from_iter([("name".to_string(), Value::String(name.clone()))]);
                    &shorthand
                }
                _ => continue,
            };
            let Some(executable) = self.recovered(self.executable_of(map, index, list_property, scope, declaring_path))? else { continue };
            match executable {
                Executable::Found(field, value) => {
                    let walked = self.walk_executable(field, &value, map, origin, &property, scope);
                    self.recovered(walked)?;
                }
                Executable::Pending(field, reference) => self.inventory.pending.push(PendingReference {
                    owner: scope.owner, source_path: declaring_path.to_path_buf(),
                    property: property_child(&property, field.key()), reference,
                }),
                Executable::None => {}
            }
        }
        Ok(())
    }

    /// The executable an item declares, or the one its owner's `template:`
    /// fills in for it, through the shared renderer's single-default fill
    /// (the defaults before it filled in authored order). A default reading
    /// an input its owner misses is left pending.
    fn executable_of(
        &self, map: &Map<String, Value>, index: usize, list_property: &str, scope: &Scope<'_>, declaring_path: &Path,
    ) -> Result<Executable, CompositionError> {
        if let Some((key, value)) = map.iter().find(|(key, _)| reserved::is_executable_key(key)) {
            let field = ExecutableField::from_key(key).expect("filtered to executable keys");
            return Ok(Executable::Found(field, value.clone()));
        }
        let Some(template) = scope.template else { return Ok(Executable::None) };
        let Some((key, default)) = template.iter().find(|(key, _)| reserved::is_executable_key(key)) else {
            return Ok(Executable::None);
        };
        let field = ExecutableField::from_key(key).expect("filtered to executable keys");
        if let Value::String(raw) = default && reads_template(raw) && self.owner_missing(scope.owner) {
            return Ok(Executable::Pending(field, raw.clone()));
        }
        let render = formal::FormalRender {
            file_resolution_context: self.options.file_resolution_context,
            compose_context: Some(self.options.compose_context),
            recover: false,
            slot_session: self.options.slot_session,
        };
        let filled = formal::fill_template_default(
            template, key, map, index, &*scope.values, declaring_path, list_property, render,
        )?;
        Ok(filled.map_or(Executable::None, |value| Executable::Found(field, value)))
    }

    /// Record a reference as pending when it reads a template while its owner
    /// is missing an input.
    fn pending(&mut self, reference: &str, scope: &Scope<'_>, origin: &Path, property: &str) -> bool {
        let pending = reads_template(reference) && self.owner_missing(scope.owner);
        if pending {
            self.inventory.pending.push(PendingReference {
                owner: scope.owner, source_path: origin.to_path_buf(),
                property: property.to_string(), reference: reference.to_string(),
            });
        }
        pending
    }

    /// Follow one executable. `options` is the task's map (its options, and
    /// for a list item its state too).
    /// Walk one executable. A failure raised without a site is located at
    /// the executable's field ([`CompositionError::locate_sequence`]), as the
    /// graph walk locates it.
    fn walk_executable(
        &mut self, field: ExecutableField, value: &Value, options: &Map<String, Value>, origin: &Path,
        property: &str, scope: &Scope<'_>,
    ) -> Result<(), CompositionError> {
        let action_property = property_child(property, field.key());
        self.walk_executable_unlocated(field, value, options, origin, property, &action_property, scope)
            .map_err(|error| error.locate_sequence(origin, &action_property, None))
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_executable_unlocated(
        &mut self, field: ExecutableField, value: &Value, options: &Map<String, Value>, origin: &Path,
        property: &str, action_property: &str, scope: &Scope<'_>,
    ) -> Result<(), CompositionError> {
        match field {
            ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt => {
                let reference = expect_reference(value, field, property, origin, action_property)?;
                if self.pending(&reference, scope, origin, action_property) {
                    return Ok(());
                }
                let reference = if reads_template(&reference) {
                    let state = super::reapproval::early_binding_state(&scope.bound_values(), self.options.compose_context.clone())?;
                    let Some(value) = self.loader.resolve_target_value(&Value::String(reference), &state, origin)? else { return Ok(()) };
                    expect_reference(&value, field, property, origin, action_property)?
                } else { reference };
                let path = self.loader.resolve_reference(&reference, origin, field)?;
                if let Some(source) = self.loader.called_markdown(&path, field, origin, action_property)? {
                    super::reject_prompt_sequence_options(options, origin, property)?;
                    return self.walk_markdown_call(&source, origin, action_property, scope, options);
                }
                if field == ExecutableField::Prompt
                    && crate::composition::classify_document(&path, None) == Some(crate::composition::DocumentClass::DataSequence)
                {
                    super::reject_prompt_sequence_options(options, origin, property)?;
                    let reference = SequenceReference { reference, offset: None, operator: None };
                    return self.walk_reference(&reference, origin, action_property, scope, InputOwnerRole::Nested, options);
                }
                let path = self.loader.load_prompt(&reference, path, field)?;
                let prompt = InputPrompt {
                    path, source_path: origin.to_path_buf(), property: property.to_string(),
                    owner: scope.owner, with: option_map(options, "with"),
                };
                if !self.inventory.prompts.iter().any(|known| known.path == prompt.path && known.with == prompt.with) {
                    self.inventory.prompts.push(prompt);
                }
            }
            ExecutableField::Sequence => {
                let resolved;
                let value = if value.as_str().is_some_and(reads_template) {
                    let state = super::reapproval::early_binding_state(&scope.bound_values(), self.options.compose_context.clone())?;
                    let Some(target) = self.loader.resolve_target_value(value, &state, origin)? else { return Ok(()) };
                    resolved = target;
                    &resolved
                } else { value };
                match grammar::classify_source(value)? {
                SequenceSourceSpec::Inline(items) => {
                    let declarations = declarations::inline_container_declarations(options, origin, property)?;
                    self.inventory.inline_containers.push(InlineContainer {
                        source_path: origin.to_path_buf(), property: property.to_string(),
                        owner: scope.owner, checks: declarations.check.is_some(),
                    });
                    let check = declarations.check.map(|check| {
                        self.loader.graph.nested_sources.prepared_schema(
                            check, origin, &property_child(property, declarations::CHECK_KEY), origin,
                            self.options.file_resolution_context,
                        )
                    }).transpose()?;
                    let inner = self.selection_scope(origin, scope, options, declarations.template, check.as_ref())?;
                    self.walk_items(&items, origin, origin, action_property, &inner)?;
                }
                SequenceSourceSpec::Reference(reference) => {
                    if !self.pending(&reference.reference, scope, origin, action_property) {
                        self.walk_reference(&reference, origin, action_property, scope, InputOwnerRole::Nested, options)?;
                    }
                }
                SequenceSourceSpec::Expression(_) | SequenceSourceSpec::Shell(_) => {
                    return Err(CompositionError::sequence_invalid(
                        crate::composition::error::Fault::of(crate::composition::error::SequenceRule::NestedSourceType),
                        "a nested `sequence:` must be a list or file reference",
                        crate::composition::SequenceSite::at(origin, action_property),
                    ));
                }
                }
            }
            ExecutableField::Group => self.walk_group(value, origin, action_property, scope)?,
            ExecutableField::Task => {
                let reference = expect_reference(value, field, property, origin, action_property)?;
                if self.pending(&reference, scope, origin, action_property) {
                    return Ok(());
                }
                let reference = if reads_template(&reference) {
                    let state = super::reapproval::early_binding_state(&scope.bound_values(), self.options.compose_context.clone())?;
                    let Some(value) = self.loader.resolve_target_value(&Value::String(reference), &state, origin)? else { return Ok(()) };
                    expect_reference(&value, field, property, origin, action_property)?
                } else { reference };
                let path = self.loader.resolve_reference(&reference, origin, ExecutableField::Task)?;
                let (document, _) = self.loader.load_data_document(&path, ExecutableField::Task, None)?;
                source_resolution::reject_list_dispatch(&document.value, &path, document.text(), origin, action_property)?;
                let root = expect_object(&document.value, "task file", &path)?;
                expect_kind(root, "task", &path)?;
                let (field, value, options) = parse_task_object(root, &path, "", self.options.recover)?;
                self.loader.enter(&path)?;
                let leaf = Scope { owner: scope.owner, template: None, values: Arc::clone(&scope.values), layers: scope.layers.clone(), isolation: scope.isolation.clone() };
                let result = self.walk_executable(field, &value, &options, &path, "", &leaf);
                self.loader.leave();
                result?;
            }
            ExecutableField::Shell | ExecutableField::SideEffect => {}
        }
        Ok(())
    }

    fn walk_group(
        &mut self, value: &Value, origin: &Path, property: &str, scope: &Scope<'_>,
    ) -> Result<(), CompositionError> {
        let leaf = Scope { owner: scope.owner, template: None, values: Arc::clone(&scope.values), layers: scope.layers.clone(), isolation: scope.isolation.clone() };
        match value {
            Value::Object(group) => self.walk_legs(group, origin, property, &leaf),
            Value::String(raw) => {
                if self.pending(raw, scope, origin, property) {
                    return Ok(());
                }
                let (name, reference) = split_catalog_reference(raw);
                let path = self.loader.resolve_reference(&reference, origin, ExecutableField::Group)?;
                let (document, _) = self.loader.load_data_document(&path, ExecutableField::Group, None)?;
                source_resolution::reject_list_dispatch(&document.value, &path, document.text(), origin, property)?;
                let root = expect_object(&document.value, "group file", &path)?;
                let (group, group_property) = match &name {
                    Some(name) => {
                        let (index, group) = select_catalog_group(&document, root, name, &path)?;
                        (group, format!("groups[{index}]"))
                    }
                    None => {
                        expect_kind(root, "group", &path)?;
                        (root, String::new())
                    }
                };
                grammar::group_object_grammar(group, &path, &group_property)?;
                self.loader.enter_reference(&path, name)?;
                let result = self.walk_legs(group, &path, &group_property, &leaf);
                self.loader.leave();
                result
            }
            // The graph reports the shape; discovery has nothing to follow.
            _ => Ok(()),
        }
    }

    fn walk_legs(
        &mut self, group: &Map<String, Value>, origin: &Path, property: &str, scope: &Scope<'_>,
    ) -> Result<(), CompositionError> {
        for (index, leg) in group.get("tasks").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let Value::Object(leg) = leg else { continue };
            let leg_property = property_child(property, &format!("tasks[{index}]"));
            let walked = parse_task_object(leg, origin, &leg_property, self.options.recover)
                .and_then(|(field, value, options)| self.walk_executable(field, &value, &options, origin, &leg_property, scope));
            self.recovered(walked)?;
        }
        Ok(())
    }

    /// Follow a `sequence:` file reference authored at `property` in
    /// `origin`. A whole document becomes an owner of its own; a selection is
    /// data of the enclosing `owner`.
    fn walk_reference(
        &mut self, reference: &SequenceReference, origin: &Path, property: &str, scope: &Scope<'_>, role: InputOwnerRole,
        options: &Map<String, Value>,
    ) -> Result<(), CompositionError> {
        let path = self.loader.resolve_reference(&reference.reference, origin, ExecutableField::Sequence)?;
        self.loader.enter(&path)?;
        let result = self.walk_referenced(reference, &path, origin, property, scope, role, options);
        self.loader.leave();
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_referenced(
        &mut self, reference: &SequenceReference, path: &Path, origin: &Path, property: &str, scope: &Scope<'_>,
        role: InputOwnerRole, options: &Map<String, Value>,
    ) -> Result<(), CompositionError> {
        let unread_owner = self.options.recover.then_some(reference);
        let (document, _) = self.loader.load_data_document(path, ExecutableField::Sequence, unread_owner)?;
        let source_role = if role == InputOwnerRole::RootReference {
            source_resolution::SequenceSourceRole::for_path(origin)
        } else {
            source_resolution::SequenceSourceRole::ExecutableTasks
        };
        if source_role == source_resolution::SequenceSourceRole::MarkdownStates && !source_role.formal(&document.value, reference) {
            return Ok(());
        }
        if source_resolution::is_whole_reference(reference) {
            source_resolution::reject_list_dispatch(&document.value, path, document.text(), origin, property)?;
            if role == InputOwnerRole::Nested && document.value.get("sequence").is_some()
                && let Some(source) = document.markdown_source(path)
            {
                return self.walk_markdown_owner(&source, origin, property, scope, options);
            }
        }
        if source_role.formal(&document.value, reference) {
            let root = document.value.as_object().expect("a formal sequence has an object root");
            let keys = self.recovered(grammar::validate_sequence_root(root, path).and_then(|()| formal::formal_keys(root, path)))?;
            let mut source = source_resolution::whole_document_source(path, root, &document.orders)?;
            source.original_text = document.text().unwrap_or_default().into();
            // A root's whole reference is a call like a nested one, with no
            // `with:` of its own.
            let layers = self.call_layers(origin, scope, options)?;
            let owner = self.push_owner(&source, role, Some(origin.to_path_buf()), property.to_string(), Some(layers))?;
            let Some(keys) = keys else { return Ok(()) };
            let items = source_resolution::formal_sequence_items(root, path)?;
            let scope = Scope { owner, template: keys.template, values: Arc::clone(&self.inventory.owners[owner].values), layers: None, isolation: None };
            // A whole document's rows resolve their references from it, a
            // root reference's included, as the graph resolves them.
            return self.walk_owner_list(items, path, "sequence", &scope);
        }
        // A selection is the enclosing owner's data: its rows are read the
        // way the graph reads them, with no document of their own, and
        // resolve the explicit relative paths written in them from the
        // selected file.
        let selected = if role == InputOwnerRole::Nested {
            self.selection_scope(origin, scope, options, None, None)?
        } else {
            Scope { owner: scope.owner, template: None, values: Arc::clone(&scope.values), layers: scope.layers.clone(), isolation: scope.isolation.clone() }
        };
        let mut source_options = super::super::SequenceSourceOptions::new(self.options.file_resolution_context);
        if let Some(session) = self.options.slot_session { source_options = source_options.with_slot_session(session); }
        // A recovering discovery skips a selected row that does not read, or
        // whose executable fails, as it skips an authored one; the graph walk
        // reports it.
        let recovered = if self.options.recover {
            source_resolution::plan_referenced_sequence_recovering(
                reference, path, &document.value, Arc::clone(&document.orders), origin, &*selected.values, true, &source_options, &mut Vec::new(),
            )?.0
        } else {
            super::super::normalize::RecoveredPlan::whole(source_resolution::plan_referenced_sequence(
                reference, path, &document.value, Arc::clone(&document.orders), origin, &*selected.values, true, &source_options,
            )?)
        };
        self.walk_plan_steps(&recovered.plan, recovered.ordinals, path, &selected)
    }

    fn call_layers(
        &mut self, origin: &Path, scope: &Scope<'_>, options: &Map<String, Value>,
    ) -> Result<CallerInputLayers, CompositionError> {
        let parent = &self.inventory.owners[scope.owner];
        let resolution = self.options.file_resolution_context.for_source(origin);
        let upstream = scope.layers.as_deref().or(parent.layers.as_ref()).or(self.options.caller_layers);
        let mut defaults = upstream.map(|layers| layers.data_defaults.clone()).unwrap_or_default();
        defaults.extend(super::super::caller_values::defaults_at(
            scope.values.values.get("default-values"), &self.options.file_resolution_context.for_source(&parent.path),
        ));
        defaults.extend(super::super::caller_values::defaults_at(options.get("default-values"), &resolution));
        let with = option_map(options, "with");
        let mut explicit = Map::new();
        // A whole-value copy keeps the file it copied, as the run's call does.
        let mut with_files = darkmatter::markdown::compose::FileValueBindings::default();
        if !with.is_empty() {
            let state = super::reapproval::early_binding_state(&scope.bound_values(), self.options.compose_context.clone())?;
            for (key, value) in with {
                if let Some(value) = self.loader.resolve_target_value_tracked(&value, &state, origin)? {
                    let (value, bound) = value.into_parts();
                    with_files.replace(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())], bound);
                    explicit.insert(key, value);
                } else if value.is_null() {
                    explicit.insert(key, Value::Null);
                }
            }
        }
        // Only the sender isolates: the scope's own declaration, else the
        // schema of the document that owns it.
        let isolation = scope.isolation.clone()
            .unwrap_or_else(|| source_resolution::caller_isolated_keys(&parent.path, &resolution));
        let sender_context = resolution.for_source(&parent.path);
        let sender = super::super::caller_values::Sender {
            isolation: &isolation, context: &sender_context, received: upstream, authored: Some(&parent.authored),
        };
        let snapshot = sender.snapshot(scope.values.values.iter()).with_file_values(scope.values.file_values.clone());
        Ok(sender.call(&snapshot, &explicit, &with_files, &defaults, &resolution))
    }

    fn selection_scope<'s>(
        &mut self, origin: &Path, scope: &Scope<'_>, options: &Map<String, Value>,
        template: Option<&'s Map<String, Value>>,
        check: Option<&declarations::PreparedSequenceSchema>,
    ) -> Result<Scope<'s>, CompositionError> {
        let isolation = super::super::caller_values::inline_isolation(check);
        let layers = self.call_layers(origin, scope, options)?;
        let values = super::super::document::OwnerValues { values: layers.folded_values(None), file_values: layers.folded_files() };
        Ok(Scope { owner: scope.owner, template, values: Arc::new(values), layers: Some(Arc::new(layers)), isolation: Some(isolation) })
    }

    fn walk_markdown_call(
        &mut self, source: &ResolvedCompositionSource, origin: &Path, property: &str, scope: &Scope<'_>,
        options: &Map<String, Value>,
    ) -> Result<(), CompositionError> {
        self.loader.enter(&source.resolved_path)?;
        let result = self.walk_markdown_owner(source, origin, property, scope, options);
        self.loader.leave();
        result
    }

    fn walk_markdown_owner(
        &mut self, source: &ResolvedCompositionSource, origin: &Path, property: &str, scope: &Scope<'_>,
        options: &Map<String, Value>,
    ) -> Result<(), CompositionError> {
        super::super::admit_authored_sequence(source)?;
        let layers = self.call_layers(origin, scope, options)?;
        self.push_owner(source, InputOwnerRole::Nested, Some(origin.to_path_buf()), property.into(), Some(layers))?;
        Ok(())
    }

    fn walk_plan_steps(
        &mut self, plan: &SequencePlan, ordinals: impl IntoIterator<Item = usize>, origin: &Path, scope: &Scope<'_>,
    ) -> Result<(), CompositionError> {
        for (step, ordinal) in plan.steps.iter().zip(ordinals) {
            if let Some(executable) = &step.executable {
                let walked = self.walk_executable(
                    executable.field, &executable.value, &executable.options, origin,
                    &format!("sequence[{ordinal}]"), scope,
                );
                self.recovered(walked)?;
            }
        }
        Ok(())
    }
}

/// Whether `raw` interpolates, so its value depends on the owner's inputs.
fn reads_template(raw: &str) -> bool {
    raw.contains("{{")
}

#[cfg(test)]
mod tests;
