//! Schema-aware composition preparation.
//!
//! The launch verdict judges a document by its effective schema: Claudine's
//! compiled registration as the registered host layer ([`bundle`]), the
//! matching trigger schemas of its five schema locations above it, and its
//! authored `$schema` on top (see [`load_effective_schema`]). Darkmatter's compose
//! pipeline also runs effective-schema validation between frontmatter
//! interpolation and shell expansion (see
//! `darkmatter::markdown::compose::schema_validation`). When the
//! post-override frontmatter does not satisfy that schema,
//! compose aborts with `MarkdownError::SchemaValidationFailed`, which the
//! prepare layer surfaces as `CompositionError::ComposeFailed`.
//!
//! This module wraps [`prepare_direct`] / [`prepare_inline`] so callers get
//! claudine's typed schema errors instead of a generic compose failure:
//!
//! - [`CompositionError::SchemaLoad`] when the `$schema` reference or a
//!   discovered trigger schema could not be resolved or compiled.
//! - [`CompositionError::SchemaValidation`] when one or more **required**
//!   properties or Claudine controls have the wrong type.
//! - [`CompositionError::MissingProperties`] when one or more properties
//!   due now are missing: for an agent prompt a `required; eager` one, for a
//!   container any `required` one ([`SchemaUse`]). Carries the property
//!   metadata Phase 3 needs to drive the interactive TUI.
//!
//! Invalid **optional** values are dropped from the markdown's frontmatter
//! and composition is retried once, except a Claudine control (a property
//! whose winning declaration is Claudine's trigger payload), which fails the
//! launch instead: see [`bundle::is_claudine_owned`]. After composition succeeds, the
//! post-shell-expanded effective frontmatter is re-validated against the
//! same schema so values produced by frontmatter `$(...)` expressions are
//! judged on their final form. Dropped properties are captured as
//! [`super::error::DroppedOptional`] entries on the returned
//! [`PreparedComposition`] / [`PreValidatedSchema`] so the CLI can render a
//! user-visible warning to stderr; `tracing::warn!` events still fire for
//! anyone running with structured tracing enabled.
//!
//! The current launch contract is documented in
//! [Composition](../../../../docs/topics/composition.md).

use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema};
use simplified_schema::{
    Constraint, PropertyAtom, PropertyDef, SchemaError, SchemaOriginKind, SchemaShape, SchemaRoot, SimplifiedType,
    TypeExpr, ValidationProblem, ValidationProblemCode, ValidationProblemKind,
};

use super::error::{
    CompositionError, DroppedOptional, DroppedOptionalSource, DroppedOptionalStage,
    InteractiveShape, MissingProperty, TextFormat,
};
use super::prepare::{
    PrepareOptions, PromptSource, ResolvedIdentitySelector, prepare_direct_with_prompt_selecting,
    prepare_inline_selecting,
};
use super::types::{CompositionMode, PreparedComposition, ResolvedCompositionSource};
use darkmatter::markdown::schemas::ValidationReport;
use simplified_schema::{PositionMap, SchemaPhase};

pub mod bundle;
pub mod classify;
pub mod findings;
pub mod globals;
pub mod shipped;
mod status_render;
pub mod supplied;
pub mod translate;

pub use classify::*;
pub use findings::{TriggerFindings, TriggerWarning};
pub use status_render::{
    description_suffix, escape_schema_prose, render_optional_line, render_required_line,
    schema_status_report_prose,
};
pub(in crate::composition) use translate::schema_error_to_composition_error;
use translate::*;

/// What a schema-validated read of a document is for, which decides when its
/// `required` properties are due.
///
/// One container can be invoked inline or referenced from a file, and one
/// prompt can run as `compose` or `inline-compose`; the verdict depends on
/// the use alone, never on the composition mode or on how the document was
/// reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaUse {
    /// An agent prompt in either composition mode. Judged at
    /// [`SchemaPhase::Launch`]: a supplied value must be valid, an absent
    /// `required; eager` property is missing (and collectable), and an absent
    /// required-but-not-eager property is deferred to the completion verdict.
    /// A top-level `null` the document itself wrote for such a property is a
    /// placeholder, treated as absent
    /// ([`EffectiveSchema::validate_prompt_launch`]).
    Prompt,
    /// A sequence or group container's own inputs, which it reads to build
    /// and feed its children. No provider completes it, so it is judged by
    /// the unphased authoring contract: every `required` property is due
    /// when the container is prepared.
    Container,
}

impl SchemaUse {
    /// The schema phase this use's launch verdict is judged at.
    #[must_use]
    pub const fn phase(self) -> Option<SchemaPhase> {
        match self {
            Self::Prompt => Some(SchemaPhase::Launch),
            Self::Container => None,
        }
    }
}

/// Inputs controlling whether interactive collection of missing required
/// properties is permitted for this run.
///
/// Per Phase 2 Task 4, Interactive Mode is allowed only when **all** flags
/// resolve to `true`: the user has not disabled `prompt_for_missing`, stdin
/// and stderr are both TTYs, and `--silent` is not in effect.
///
/// The library itself never decides whether to enter the interactive loop —
/// the CLI does, by checking [`Self::allowed`] and either prompting the
/// user (Phase 3) or surfacing the [`CompositionError::MissingProperties`]
/// returned by [`prepare_direct_with_schema`] / [`prepare_inline_with_schema`].
///
/// All fields default to `false` so a freshly-constructed value is always
/// in the "interactive denied" state — callers must opt in to each signal
/// explicitly. The user config's `prompt_for_missing` defaults to `true`,
/// but the CLI is expected to populate this field from the resolved config
/// before calling [`Self::allowed`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InteractiveSchemaOptions {
    /// User config `prompt_for_missing`.
    pub prompt_for_missing: bool,
    /// `true` when stdin is attached to a TTY.
    pub stdin_is_tty: bool,
    /// `true` when stderr is attached to a TTY.
    pub stderr_is_tty: bool,
    /// `true` when `--silent` was passed to the command.
    pub silent: bool,
}

impl InteractiveSchemaOptions {
    /// Returns `true` when the four input flags permit prompting.
    ///
    /// The decision to prompt depends **only** on the four documented
    /// signals held in this struct:
    ///
    /// - `prompt_for_missing` (user-configurable default `true`)
    /// - `stdin_is_tty`
    /// - `stderr_is_tty`
    /// - `!silent`
    ///
    /// It **must not** depend on the resolved session interactivity value
    /// (`session_interactive`). Schema collection is a pre-session
    /// preparation step: this function runs (and any interactive prompt
    /// completes) before the provider child process is spawned, regardless
    /// of whether the eventual session mode is interactive or
    /// non-interactive. Callers must ensure that ordering.
    ///
    /// The plan's full rule also requires that at least one required
    /// property be missing and that no required values be present-but-invalid.
    /// Those extra conditions are checked by the validation layer (which
    /// only emits [`CompositionError::MissingProperties`] when the missing
    /// case applies) and by callers (which know whether they are already
    /// rendering a hard validation error).
    pub const fn allowed(self) -> bool {
        self.prompt_for_missing && self.stdin_is_tty && self.stderr_is_tty && !self.silent
    }
}

/// Wrap [`prepare_direct`] with schema-aware error categorization and
/// automatic drop-and-retry for invalid optional frontmatter values.
///
/// ## Errors
///
/// Returns [`CompositionError::SchemaLoad`] when the document's `$schema`
/// reference cannot be loaded or compiled,
/// [`CompositionError::SchemaValidation`] when a required value has the
/// wrong type, [`CompositionError::MissingProperties`] when a required
/// value is absent, or any other [`CompositionError`] surfaced by
/// composition (shell expansion, etc.).
pub fn prepare_direct_with_schema(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
) -> Result<PreparedComposition, CompositionError> {
    prepare_with_schema(
        source,
        options,
        PrepareMode::Direct(PromptSource::ComposedBody, None),
    )
}

/// [`prepare_direct_with_schema`], choosing the launch identity the body
/// renders with from the document's resolved frontmatter.
///
/// `select` is called once the frontmatter is resolved, every frontmatter
/// `$( … )` included, and before the body renders, with the hints that
/// frontmatter names and the composition environment to edit; see
/// [`ResolvedIdentitySelector`]. The single compose runs each frontmatter and
/// body command once.
///
/// ## Errors
///
/// As [`prepare_direct_with_schema`], plus `select`'s, which ends the
/// preparation before the body renders.
pub fn prepare_direct_with_schema_selecting(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    select: &ResolvedIdentitySelector<'_>,
) -> Result<PreparedComposition, CompositionError> {
    prepare_with_schema(source, options, PrepareMode::Direct(PromptSource::ComposedBody, Some(select)))
}

/// [`prepare_direct_with_schema`] for a caller-supplied prompt.
///
/// The direct-wrapper passthrough case composes the document only for its
/// effective frontmatter, so it needs the schema layer's categorization
/// without the composed body becoming the prompt. Splitting this out is what
/// lets the harness route reach the same typed schema errors as the `compose`
/// and `sequence` routes; see [`prepare_document`][super::prepare_document].
///
/// ## Errors
///
/// See [`prepare_direct_with_schema`].
pub fn prepare_direct_with_schema_and_prompt(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    prompt_source: PromptSource,
) -> Result<PreparedComposition, CompositionError> {
    prepare_with_schema(source, options, PrepareMode::Direct(prompt_source, None))
}

pub(super) fn prepare_direct_with_schema_and_prompt_selecting(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    prompt_source: PromptSource,
    select: Option<&ResolvedIdentitySelector<'_>>,
) -> Result<PreparedComposition, CompositionError> {
    prepare_with_schema(source, options, PrepareMode::Direct(prompt_source, select))
}

/// Wrap [`prepare_inline`] with schema-aware error categorization and
/// automatic drop-and-retry for invalid optional frontmatter values.
///
/// ## Errors
///
/// See [`prepare_direct_with_schema`]; the same set of typed schema errors
/// is surfaced for inline composition.
pub fn prepare_inline_with_schema(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
) -> Result<PreparedComposition, CompositionError> {
    prepare_with_schema(source, options, PrepareMode::Inline(None))
}

/// [`prepare_inline_with_schema`], choosing the launch identity as
/// [`prepare_direct_with_schema_selecting`] does.
///
/// ## Errors
///
/// As [`prepare_inline_with_schema`], plus `select`'s.
pub fn prepare_inline_with_schema_selecting(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    select: &ResolvedIdentitySelector<'_>,
) -> Result<PreparedComposition, CompositionError> {
    prepare_with_schema(source, options, PrepareMode::Inline(Some(select)))
}

/// A document's values alone, judged for `schema_use` with the same
/// categorization and drop-and-retry rules as a full preparation, without
/// reading the body or running a shell: a sequence owner's
/// ([`crate::composition::sequence::document::prepare_sequence_document_values`])
/// or a prompt's
/// ([`crate::composition::sequence::document::prepare_prompt_values_with_schema`]).
///
/// ## Errors
///
/// As [`prepare_direct_with_schema`], minus the body-only failures.
pub(crate) fn prepare_values_with_schema(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: CompositionMode,
    schema_use: SchemaUse,
) -> Result<PreparedComposition, CompositionError> {
    prepare_with_schema(source, options, PrepareMode::Values(mode, schema_use))
}

/// A dry run's [`prepare_direct_with_schema`] (or
/// [`prepare_inline_with_schema`] for an inline `mode`): a composition the
/// schema refuses is classified exactly as there, so an invalid optional a
/// real run drops is dropped and the composition retried. Returns the
/// preparation, or its failure, beside every drop it made.
///
/// A failure the classifier refuses without dropping anything is returned as
/// the composition reported it, with each problem typed and located, less
/// the invalid optionals beside an invalid required value: the run's error
/// lists only the required problems, and each such optional is returned as
/// the drop the run makes once that value is fixed. One met after a drop is
/// the retry's, as a real run meets it. The post-shell
/// re-validation is not made: a passive composition expands no `$( … )` and
/// leaves what reads a value it does not know as written, so its completed
/// frontmatter holds no final values to judge again.
pub fn prepare_passive_with_schema(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: CompositionMode,
) -> (Result<PreparedComposition, CompositionError>, Vec<DroppedOptional>) {
    let mode = match mode {
        CompositionMode::InlineFrontmatterPrompt => PrepareMode::Inline(None),
        CompositionMode::ChainedDocument => PrepareMode::Direct(PromptSource::ComposedBody, None),
    };
    let mut dropped = Vec::new();
    let failure = match run_prepare(source, options.clone(), &mode) {
        Ok(prepared) => return (Ok(prepared), dropped),
        Err(failure) => failure,
    };
    let CompositionError::ComposeFailed(MarkdownError::SchemaValidationFailed { problems, summary, .. }) = &failure
    else {
        return (Err(failure), dropped);
    };
    if problems.is_empty() {
        return (Err(failure), dropped);
    }
    let beside = translate::refusal_beside_optionals(source, &options, &mode, problems);
    let recovered =
        translate::translate_schema_failure(source, options, &mode, problems.clone(), summary.clone(), None, &mut dropped);
    match recovered {
        Ok(mut prepared) => {
            prepared.dropped_optionals.clone_from(&dropped);
            (Ok(prepared), dropped)
        }
        Err(retried) if !dropped.is_empty() => (Err(retried), dropped),
        // An invalid required value refuses before any optional is dropped:
        // the run's error lists the required problems alone, each kept as
        // the composition typed and located it, and an optional beside them
        // is the drop it warns about once the required value is fixed.
        Err(CompositionError::SchemaValidation { .. }) => match beside {
            Some((required, drops)) => {
                let mut narrowed = failure;
                if let CompositionError::ComposeFailed(MarkdownError::SchemaValidationFailed { problems, .. }) = &mut narrowed {
                    problems.retain(|problem| required.contains(&problem.path));
                }
                (Err(narrowed), drops)
            }
            None => (Err(failure), dropped),
        },
        Err(_) => (Err(failure), dropped),
    }
}

/// The preparation a schema-aware entry runs (and reruns after dropping an
/// invalid optional), with its identity selector, if any.
#[derive(Clone)]
pub(super) enum PrepareMode<'s> {
    Direct(PromptSource, Option<&'s ResolvedIdentitySelector<'s>>),
    Inline(Option<&'s ResolvedIdentitySelector<'s>>),
    /// A document's values in this composition mode, for this use: the
    /// frontmatter surface only, with shells left unexpanded.
    Values(CompositionMode, SchemaUse),
}

impl PrepareMode<'_> {
    /// What this preparation's verdict is for: a full preparation always
    /// prepares a prompt.
    pub(super) fn schema_use(&self) -> SchemaUse {
        match self {
            Self::Direct(..) | Self::Inline(_) => SchemaUse::Prompt,
            Self::Values(_, schema_use) => *schema_use,
        }
    }
}

fn prepare_with_schema(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: PrepareMode<'_>,
) -> Result<PreparedComposition, CompositionError> {
    let set_overrides = options.set_overrides.clone();
    prepare_with_schema_verdict(source, options, mode).map_err(|err| {
        prefer_removed_grammar(source, &build_effective_instance(source, set_overrides.as_ref()), err)
    })
}

fn prepare_with_schema_verdict(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: PrepareMode<'_>,
) -> Result<PreparedComposition, CompositionError> {
    let mut dropped: Vec<DroppedOptional> = Vec::new();
    let authored = super::prepare::authored_lifecycle_values(source, &options);
    let document_keys = document_authored_keys(source, &options.supplied_keys(), options.inherited.as_ref());
    let prepared = match run_prepare(source, options.clone(), &mode) {
        Ok(prepared) => prepared,
        Err(err) => handle_compose_error(source, options, &mode, err, &mut dropped)?,
    };
    // Re-validate the post-shell-expanded effective frontmatter and apply
    // the same typed error / drop-and-retry rules so values that became
    // invalid (or now satisfy the schema) after `$(...)` expansion are
    // judged on their final form.
    post_shell_validate(source, prepared, dropped, &authored, document_keys)
}

/// The top-level keys of `source` whose value is the document's own
/// ([`document_owned_keys`]). Only these can hold a prompt launch placeholder
/// ([`SchemaUse::Prompt`]).
fn document_authored_keys(
    source: &ResolvedCompositionSource,
    supplied: &std::collections::BTreeSet<String>,
    inherited: Option<&crate::composition::InheritedInputs>,
) -> std::collections::BTreeSet<String> {
    let authored = source.markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect();
    document_owned_keys(&authored, supplied, inherited)
}

/// The keys of `authored` whose winning value is the document's own, decided
/// before composition records a winner: a key no caller layer in `supplied`
/// (setters, `with`, data overrides, a retry overlay) replaces, and not a
/// literal `null` that `inherited` state also holds, since the caller's value
/// wins beneath a document `null` (and a caller's `null` is its own). A
/// document expression wins over inherited state whatever it resolves to, so
/// it stays the document's.
pub(crate) fn document_owned_keys(
    authored: &serde_json::Map<String, serde_json::Value>,
    supplied: &std::collections::BTreeSet<String>,
    inherited: Option<&crate::composition::InheritedInputs>,
) -> std::collections::BTreeSet<String> {
    authored
        .iter()
        .filter(|(key, _)| !supplied.contains(*key))
        .filter(|(key, value)| !value.is_null() || inherited.is_none_or(|inherited| !inherited.values.contains_key(*key)))
        .map(|(key, _)| key.clone())
        .collect()
}

/// The top-level keys of `set_overrides`.
fn override_keys(set_overrides: Option<&serde_json::Value>) -> std::collections::BTreeSet<String> {
    set_overrides
        .and_then(serde_json::Value::as_object)
        .map(|overrides| overrides.keys().cloned().collect())
        .unwrap_or_default()
}

fn run_prepare(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: &PrepareMode<'_>,
) -> Result<PreparedComposition, CompositionError> {
    match mode {
        PrepareMode::Direct(prompt_source, select) => {
            prepare_direct_with_prompt_selecting(source, options, prompt_source.clone(), *select)
        }
        PrepareMode::Inline(select) => prepare_inline_selecting(source, options, *select),
        PrepareMode::Values(mode, schema_use) => super::prepare::prepare_values_on(source, options, *mode, *schema_use),
    }
}

/// Re-validate the post-shell-expanded effective frontmatter against the
/// schema retained on the prepared composition, for that preparation's
/// [`SchemaUse`], and record the launch report.
///
/// The categorization mirrors the compose-time translator: invalid required
/// values fail, droppable invalid optionals are removed and re-judged, and
/// missing launch-required values surface as [`CompositionError::MissingProperties`].
/// A prompt's verdict treats a placeholder among `document_keys` (the keys
/// whose value the document wrote; a key the composition credits to another
/// supplier is dropped from them here) as absent.
fn post_shell_validate(
    source: &ResolvedCompositionSource,
    mut prepared: PreparedComposition,
    mut dropped: Vec<DroppedOptional>,
    authored: &serde_json::Value,
    mut document_keys: std::collections::BTreeSet<String>,
) -> Result<PreparedComposition, CompositionError> {
    // No `$schema` (or a deferred read that could not prepare it) → no
    // validation work to do. The retained launch schema is the one resolved
    // during preparation; nothing here resolves the declaration again.
    let Some((effective, schema_use)) = prepared
        .launch_schema
        .as_ref()
        .map(|launch| (launch.effective.clone(), launch.schema_use))
    else {
        prepared.dropped_optionals = dropped;
        return Ok(prepared);
    };
    let phase = schema_use.phase();
    document_keys.retain(|key| {
        prepared
            .value_winners
            .source_of(key)
            .is_none_or(|source| source.tier() == darkmatter::markdown::compose::SourceTier::Document)
    });
    // An authored raw JSON Schema has no per-property metadata to categorize,
    // and Darkmatter's compose-time stage already applied its `required`
    // fail-fast; only the properties a trigger declares are judged here.
    let trigger_declared_only = effective.simplified.is_none()
        && source.markdown.frontmatter().as_map().contains_key("$schema");

    let files = prepared.file_values.clone();
    // A selected file is judged as the entry its preparation selected (its
    // spelling looked up again from this document would name another), and
    // its `match()` from the context that selected it: an imported default's
    // glob reads its declaring file's folder.
    let effective = effective.with_file_values(&files);
    let judge = |instance: &serde_json::Value| -> Result<ValidationReport, CompositionError> {
        let instance = files.operands(instance);
        let instance = instance.as_ref();
        // The instance is completed; its lifecycle flags count as written
        // only where the author wrote them, as the lifecycle parser reads them.
        let judged = match schema_use {
            SchemaUse::Prompt => effective
                .validate_prompt_launch_completed(instance, authored, &document_keys)
                .map(|launch| launch.report),
            SchemaUse::Container => effective.validate_completed(instance, authored, phase),
        };
        let mut report = judged.map_err(|error| {
            schema_error_to_composition_error(&source.resolved_path, error.to_string(), Some(&error))
        })?;
        if trigger_declared_only {
            report.problems.retain(|problem| {
                top_level_pointer_segment(&problem.path).is_some_and(|name| {
                    effective
                        .origins
                        .get(&name)
                        .is_some_and(|origin| origin.kind == SchemaOriginKind::Trigger)
                })
            });
            report.valid = report.problems.is_empty();
        }
        Ok(report)
    };
    let finish = |mut prepared: PreparedComposition,
                  dropped: Vec<DroppedOptional>,
                  validation: &ValidationReport| {
        let report = status_report_from_validation(
            &effective,
            phase,
            &source.resolved_path,
            instance_map(&prepared.effective_frontmatter),
            validation,
        );
        let placeholders = match schema_use {
            SchemaUse::Prompt => effective.prompt_launch_instance(&prepared.effective_frontmatter, &document_keys).placeholders,
            SchemaUse::Container => Default::default(),
        };
        if let Some(launch) = prepared.launch_schema.as_mut() {
            launch.report = report;
            launch.placeholders = placeholders;
        }
        prepared.dropped_optionals = dropped;
        prepared
    };

    let report = judge(&prepared.effective_frontmatter)?;
    if report.valid {
        return Ok(finish(prepared, dropped, &report));
    }

    let mut categorized = categorize_problems(&report.problems, Some(&effective), phase);
    if schema_use == SchemaUse::Container {
        // A container judges the authored contract: a required property whose
        // own expression resolved to `null` is a gap the caller fills before
        // it runs, not a wrong-type value. A prompt's verdict already treats
        // the document's own `null` as a placeholder.
        promote_null_required_to_missing(
            &mut categorized,
            Some(&effective),
            Some(&prepared.effective_frontmatter),
        );
    }

    if !categorized.invalid_required.is_empty() {
        return Err(build_schema_validation_error(
            &source.resolved_path,
            &categorized.invalid_required,
        ));
    }

    if !categorized.invalid_optional.is_empty() {
        let droppable = filter_droppable_invalid_optionals(&categorized.invalid_optional, Some(&effective));
        if droppable.len() != categorized.invalid_optional.len() {
            let hard: Vec<_> = categorized
                .invalid_optional
                .iter()
                .filter(|problem| {
                    !droppable.iter().any(|droppable_problem| {
                        droppable_problem.path == problem.path
                            && droppable_problem.message == problem.message
                    })
                })
                .cloned()
                .collect();
            return Err(build_schema_validation_error(&source.resolved_path, &hard));
        }
        // Drop invalid optionals from the composed effective frontmatter
        // and revalidate. Track each as a post-shell drop so the CLI can
        // surface a warning to the user.
        let map = match prepared.effective_frontmatter.as_object_mut() {
            Some(m) => m,
            None => return Ok(finish(prepared, dropped, &report)),
        };
        for problem in &droppable {
            let Some(name) = top_level_pointer_segment(&problem.path) else {
                continue;
            };
            if map.remove(&name).is_some() {
                prepared.file_values.remove_subtree(&[darkmatter::markdown::compose::ValuePathSegment::Key(name.clone())]);
                tracing::warn!(
                    property = %name,
                    pointer = %problem.path,
                    message = %problem.message,
                    "dropping optional schema property with invalid value (post-shell expansion)",
                );
                dropped.push(dropped_optional(name, DroppedOptionalSource::Composed, DroppedOptionalStage::PostShellExpansion, problem));
            }
        }

        // Re-validate after dropping invalid optionals. If a required
        // value is still missing or invalid, surface it.
        let report2 = judge(&prepared.effective_frontmatter)?;
        if !report2.valid {
            let mut categorized2 =
                categorize_problems(&report2.problems, Some(&effective), phase);
            if schema_use == SchemaUse::Container {
                promote_null_required_to_missing(
                    &mut categorized2,
                    Some(&effective),
                    Some(&prepared.effective_frontmatter),
                );
            }
            if !categorized2.invalid_required.is_empty() {
                return Err(build_schema_validation_error(
                    &source.resolved_path,
                    &categorized2.invalid_required,
                ));
            }
            if !categorized2.missing_required.is_empty() {
                return Err(build_missing_properties_error(
                    source,
                    &categorized2.missing_required,
                    &categorized2.pointer_paths,
                ));
            }
        }

        return Ok(finish(prepared, dropped, &report2));
    }

    if !categorized.missing_required.is_empty() {
        return Err(build_missing_properties_error(
            source,
            &categorized.missing_required,
            &categorized.pointer_paths,
        ));
    }

    // Fall-through: residual problems we couldn't classify. Surface a
    // generic SchemaValidation so the user still sees the failure.
    Err(CompositionError::SchemaValidation {
        source_path: source.resolved_path.clone(),
        message: "post-shell schema validation failed".to_string(),
        problems: report.problems.iter().map(|p| p.path.clone()).collect(),
        failures: translate::resolution_failures(&report.problems),
        violations: report.problems,
    })
}

/// The refusal a real launch's post-shell verdict makes of a Claudine
/// control, judged on `prepared`'s completed frontmatter: every problem on
/// a top-level property whose winning declaration is Claudine's
/// ([`bundle::is_claudine_owned`]: `exit_expressions: 5`, `mode: true`,
/// `timeout: ""`, a lifecycle action's operand), which a launch never drops.
///
/// The composition stage judges no Claudine control (its schema has no
/// Claudine registration, and the lifecycle events are excluded from it),
/// and a passive preparation makes no post-shell pass
/// ([`prepare_passive_with_schema`]), so these are exactly the launch
/// verdict's problems a dry run's preview cannot report. `authored` is what
/// the author wrote (the source frontmatter under the caller's values), so
/// a lifecycle flag the schema filled counts as written only where the
/// author wrote it, as the launch judges it. A property `judged` refuses
/// (one whose value is known only at launch) is never judged. `None` when
/// no schema was retained or no judged control is refused.
#[must_use]
pub fn launch_control_refusal(
    prepared: &PreparedComposition,
    authored: &serde_json::Value,
    judged: impl Fn(&str) -> bool,
) -> Option<CompositionError> {
    let launch = prepared.launch_schema.as_ref()?;
    let instance = prepared.file_values.operands(&prepared.effective_frontmatter);
    // Each bound leaf is judged as composition judged it: its entry, from
    // the context that selected it.
    let effective = launch.effective.clone().with_file_values(&prepared.file_values);
    let report = match effective.validate_completed(&instance, authored, launch.phase()) {
        Ok(report) => report,
        Err(error) => {
            return Some(schema_error_to_composition_error(&prepared.resolved_path, error.to_string(), Some(&error)));
        }
    };
    let refused: Vec<ValidationProblem> = report
        .problems
        .into_iter()
        .filter(|problem| {
            top_level_pointer_segment(&problem.path)
                .is_some_and(|name| judged(&name) && bundle::is_claudine_owned(&launch.effective, &name))
        })
        .collect();
    (!refused.is_empty()).then(|| build_schema_validation_error(&prepared.resolved_path, &refused))
}

/// Whether `property` is a Claudine control of `prepared`: its winning
/// declaration is Claudine's ([`bundle::is_claudine_owned`]), so the
/// launch's own verdict, never the composition's, judges it
/// ([`launch_control_refusal`]). `false` when no schema was retained.
#[must_use]
pub fn is_launch_control(prepared: &PreparedComposition, property: &str) -> bool {
    prepared.launch_schema.as_ref().is_some_and(|launch| bundle::is_claudine_owned(&launch.effective, property))
}

/// The launch controls whose authored values can be judged without a prompt
/// preview. One refusal per top-level property, alongside the controls
/// whose values still need rendering.
#[derive(Default)]
pub struct AuthoredLaunchControls {
    /// Claudine-owned properties refused by the early launch schema.
    pub refusals: Vec<(String, CompositionError)>,
    /// Controls or requested value keys whose inputs or rendering are pending.
    pub pending: Vec<String>,
    /// Values supplied by schema defaults, including authored declarations.
    pub defaults: Vec<simplified_schema::AppliedDefault>,
    /// The stored validator could not finish applying defaults.
    pub defaults_unavailable: bool,
}

/// Check the authored values with the launch's stored-value validator.
///
/// `judged` excludes properties the invocation will replace before launch.
/// The validator can still report a literal problem beside a template in
/// the same collection. Only Claudine-owned refusals are projected because
/// input discovery and composition own the other schema findings.
/// `value_keys` identifies launch settings the caller consumes even when
/// another schema layer owns their declaration.
///
/// ## Errors
///
/// Returns the effective schema's preparation or validation error when no
/// control verdict can be established.
pub fn authored_launch_controls(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    schema_use: SchemaUse,
    value_keys: &[&str],
    judged: impl Fn(&str) -> bool,
) -> Result<AuthoredLaunchControls, CompositionError> {
    authored_launch_verdict(source, options, schema_use, bundle::is_claudine_owned, value_keys, judged)
}

/// The early schema's refusal of a selection hint, wherever its winning
/// declaration comes from. Other properties have their own verdicts.
///
/// ## Errors
///
/// Returns the effective schema's preparation or validation error.
pub fn authored_launch_hint_refusal(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    schema_use: SchemaUse,
    key: &str,
) -> Result<Option<CompositionError>, CompositionError> {
    let verdict = authored_launch_verdict(source, options, schema_use, |_, name| name == key, &[], |_| true)?;
    Ok(verdict.refusals.into_iter().next().map(|(_, refusal)| refusal))
}

fn authored_launch_verdict(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    schema_use: SchemaUse,
    includes: impl Fn(&EffectiveSchema, &str) -> bool,
    value_keys: &[&str],
    judged: impl Fn(&str) -> bool,
) -> Result<AuthoredLaunchControls, CompositionError> {
    let session = options.passive.as_ref();
    let _scope = session.map(|session| super::passive_scope::enter(session.clone()));
    let slots = session.map(|session| {
        super::passive_slot_session(options.invocation_context.as_ref(), &options.file_resolution_context, session.observations())
    }).transpose()?;
    let instance = build_effective_instance(source, options.set_overrides.as_ref());
    let Some(effective) = load_effective_schema(
        source,
        Some(&instance),
        options.file_ref_fallback_dir.as_deref(),
        &options.file_resolution_context,
        &options.schema_caller_records(),
        &options.trigger_findings(),
        slots.as_ref(),
    )? else {
        return Ok(AuthoredLaunchControls::default());
    };
    let is_control = |name: &str| includes(&effective, name);
    let document_keys = document_authored_keys(source, &options.supplied_keys(), options.inherited.as_ref());
    let (_, report) = validate_authored_values(source, &effective, &instance, schema_use, &document_keys)?;
    let defaults_unavailable = report.problems.iter().any(|problem| {
        problem.evidence == Some(simplified_schema::ValidationEvidence::DefaultPreparationFailed)
    });
    let defaults = report.defaults.into_iter().filter(|applied| {
        let key = &applied.path.segments()[0];
        value_keys.contains(&key.as_str())
            && judged(key)
            && !report.problems.iter().any(|problem| applied.holds(&problem.instance_path))
    }).collect();
    let pending_inputs = report.problems.iter()
        .filter(|problem| problem.kind == ValidationProblemKind::Missing && problem.instance_path.is_empty())
        .filter_map(|problem| problem.property.as_ref())
        .filter(|key| value_keys.contains(&key.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    let inherited_instance = options.inherited.as_ref()
        .map(|inherited| instance_over_inherited(source, options.set_overrides.as_ref(), inherited));
    let mut problems_by_key = std::collections::BTreeMap::<_, Vec<_>>::new();
    for problem in report.problems.into_iter().filter(|problem| {
        !takes_inherited(problem, &instance, inherited_instance.as_ref())
            && is_composition_independent(problem, &instance, &options.data_override_keys, &report.deferred)
    }) {
        if let Some(name) = top_level_pointer_segment(&problem.path).filter(|name| is_control(name) && judged(name)) {
            problems_by_key.entry(name).or_default().push(problem);
        }
    }
    let pending = instance.as_object().into_iter().flatten()
        .filter(|(key, value)| {
            (is_control(key) || value_keys.contains(&key.as_str())) && (!judged(key)
                || (!options.data_override_keys.contains(*key) && value_needs_composition(Some(value))))
        })
        .map(|(key, _)| key.clone())
        .chain(pending_inputs)
        .collect();
    let refusals = problems_by_key.into_iter()
        .map(|(key, problems)| (key, build_schema_validation_error(&source.resolved_path, &problems)))
        .collect();
    Ok(AuthoredLaunchControls { refusals, pending, defaults, defaults_unavailable })
}

fn instance_map(instance: &serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    instance.as_object().cloned().unwrap_or_default()
}

/// What the document's authored `$schema` establishes about parameter names,
/// for composition token ownership ([`super::ownership::own_arguments`]).
///
/// Reads the literal `$schema` through the same loader the composer uses (no
/// Darkmatter baseline or trigger layers, no templates, shell, or network), so
/// a schema file resolves relative to the source document. A SimplifiedSchema
/// contributes the names in every union arm; a raw JSON Schema its statically
/// declared top-level names. A `$schema` reference written as a template, or
/// a schema template whose `{{ … }}` slots are unresolved, is
/// [`SchemaParameters::Unestablished`]: ownership never evaluates either.
///
/// ## Errors
///
/// The loader's [`CompositionError`] when the schema cannot be read; ownership
/// must not guess past it.
pub fn authored_schema_parameters(
    source: &ResolvedCompositionSource,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> Result<super::ownership::SchemaParameters, CompositionError> {
    use super::ownership::SchemaParameters;

    let frontmatter = source.markdown.frontmatter().as_map();
    let Some(reference) = frontmatter.get("$schema") else {
        return Ok(SchemaParameters::NoSchema);
    };
    let templated = |text: &str| text.contains("{{") || text.contains("$(");
    let reference_is_templated = match reference {
        serde_json::Value::String(text) => templated(text),
        serde_json::Value::Array(arms) => arms
            .iter()
            .any(|arm| arm.as_str().is_some_and(templated)),
        _ => false,
    };
    if reference_is_templated {
        return Ok(SchemaParameters::Unestablished);
    }
    let callers = darkmatter::markdown::compose::CallerInputRecords::new();
    Ok(
        match authored_schemas(file_ref_fallback_dir, file_resolution_context, &callers).effective_for(&source.markdown) {
            Ok(None) => SchemaParameters::NoSchema,
            Ok(Some(schema)) => SchemaParameters::Declared(std::sync::Arc::new(move |key| {
                schema.declares_top_level_property(key)
            })),
            // Only the launch check's slot session resolves a template.
            Err(SchemaError::UnresolvedSlots(_)) => SchemaParameters::Unestablished,
            Err(err) => {
                return Err(schema_error_to_composition_error(&source.resolved_path, err.to_string(), Some(&err)));
            }
        },
    )
}

/// Resolve the effective schema a launch verdict judges the document by: the
/// matched triggers of Claudine's compiled registration (see [`bundle`]),
/// the matching trigger schemas of the document's five schema locations
/// above them, merged under the authored `$schema`.
///
/// Triggers match `snapshot`, the values the verdict is about to judge, so a
/// caller overlay or a composed value selects them as it would in the editor;
/// `None` matches the source's own frontmatter. Discovery runs from the
/// document's own context, while values resolve under the same launch context
/// the composer resolves them with, so the retained launch schema and the
/// compose-time verdict agree on every file reference. `callers` are the
/// properties a caller supplied, whose `match()` globs are judged from each
/// record's origin, as composition judges them.
///
/// Returns `Ok(None)` when no schema applies: no authored `$schema` and no
/// matching trigger. Either way, and when the authored `$schema` then fails,
/// the triggers discovery skipped as invalid are recorded in
/// `trigger_findings`; they are warnings, never a [`CompositionError`].
///
/// A template schema's `{{ … }}` slots resolve through `slot_session`, the
/// one the composition ran with, so its approvals and snapshots hold; with
/// none the template stays unresolved, which is an error.
pub(super) fn load_effective_schema(
    source: &ResolvedCompositionSource,
    snapshot: Option<&serde_json::Value>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    callers: &darkmatter::markdown::compose::CallerInputRecords,
    trigger_findings: &TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<Option<EffectiveSchema>, CompositionError> {
    let mut schemas = discover_schema_owner(
        source,
        file_ref_fallback_dir,
        file_resolution_context,
        trigger_findings,
    )?
    .with_caller_input_records(callers);
    // Without the composition's session a template schema stays passive
    // and fails as unresolved.
    if let Some(session) = slot_session {
        schemas = schemas.with_slot_session(std::sync::Arc::clone(session));
    }
    prepare_effective_schema(source, snapshot, &schemas)
}

/// The top-level keys `markdown` (the document at `path`) never passes to a
/// child implicitly: its effective schema's isolated keys under Claudine's
/// registration and its triggers, joined with Darkmatter's baseline ones and,
/// for a whole YAML document, those of the registered sequence contract.
///
/// Passive: a template `$schema` contributes what its template declares and
/// no slot is evaluated. A trigger scan that fails leaves the baseline's keys
/// alone; the document's own preparation reports that failure.
pub(crate) fn document_isolated_keys(
    markdown: &darkmatter::markdown::Markdown,
    path: &std::path::Path,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> std::sync::Arc<std::collections::BTreeSet<String>> {
    let baseline = darkmatter::markdown::schemas::darkmatter_baseline_isolated_keys();
    let schemas = bundle::with_claudine_registration(DarkmatterSchemas::new(file_resolution_context.for_source(path)))
        .with_trigger_discovery();
    let Ok(schemas) = schemas else { return std::sync::Arc::clone(baseline) };
    let keys = schemas.with_file_resolution_context(file_resolution_context.clone()).isolated_keys_for(markdown);
    // A whole YAML sequence is governed by the registered contract no
    // frontmatter trigger selects.
    let registered = (!super::sequence::data::is_markdown(path)).then(|| {
        darkmatter::markdown::schemas::isolated_keys_in_json(&shipped::formal_sequence_kind().json_schema)
    });
    if baseline.is_subset(&keys) && registered.as_ref().is_none_or(|registered| registered.is_subset(&keys)) {
        return keys;
    }
    let mut union = keys.as_ref().clone();
    union.extend(baseline.iter().cloned());
    union.extend(registered.into_iter().flatten());
    std::sync::Arc::new(union)
}

/// Discover the document's trigger schemas once, record the triggers it
/// skipped as invalid in `trigger_findings`, and own the result for the
/// caller's passes.
///
/// A failed scan (root enumeration or text read) is an error and records
/// nothing; an invalid individual trigger is a finding, never an error.
fn discover_schema_owner(
    source: &ResolvedCompositionSource,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    trigger_findings: &TriggerFindings,
) -> Result<DarkmatterSchemas, CompositionError> {
    let document_context = file_resolution_context.for_source(&source.resolved_path);
    let mut schemas = bundle::with_claudine_registration(DarkmatterSchemas::new(document_context))
        .with_trigger_discovery()
        .map_err(|err| schema_load_error(source, &err))?;
    // Recorded before any effective schema resolves, so a later authored
    // `$schema` failure is delivered with the triggers skipped before it.
    trigger_findings.record(schemas.discovery_findings());
    schemas = schemas.with_file_resolution_context(file_resolution_context.clone());
    if let Some(fallback) = file_ref_fallback_dir {
        schemas = schemas.with_file_ref_fallback_dir(fallback);
    }
    Ok(schemas)
}

/// Match the discovered triggers against `snapshot` (`None`: the source's own
/// frontmatter) and merge the matches under the authored `$schema`.
fn prepare_effective_schema(
    source: &ResolvedCompositionSource,
    snapshot: Option<&serde_json::Value>,
    schemas: &DarkmatterSchemas,
) -> Result<Option<EffectiveSchema>, CompositionError> {
    match snapshot.and_then(serde_json::Value::as_object) {
        Some(values) => schemas.effective_for(&matching_markdown(source, values)),
        None => schemas.effective_for(&source.markdown),
    }
    .map_err(|err| schema_load_error(source, &err))
}

/// A grammar/convert/shape error is a body-syntax problem (`SchemaParse`); a
/// missing file / remote URL / ambiguous reference / failed scan stays
/// `SchemaLoad`. Darkmatter hands us the typed cause directly.
fn schema_load_error(source: &ResolvedCompositionSource, err: &SchemaError) -> CompositionError {
    schema_error_to_composition_error(&source.resolved_path, err.to_string(), Some(err))
}

/// The authored `$schema` alone, with no trigger layers: what the document
/// itself declares, for decisions about the author's own parameters: which
/// argument tokens are setters, and which caller values are eager files.
pub(super) fn load_authored_schema(
    source: &ResolvedCompositionSource,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    callers: &darkmatter::markdown::compose::CallerInputRecords,
) -> Result<Option<EffectiveSchema>, CompositionError> {
    authored_schemas(file_ref_fallback_dir, file_resolution_context, callers)
        .effective_for(&source.markdown)
        .map_err(|err| schema_error_to_composition_error(&source.resolved_path, err.to_string(), Some(&err)))
}

fn authored_schemas(
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    callers: &darkmatter::markdown::compose::CallerInputRecords,
) -> DarkmatterSchemas {
    let schemas = DarkmatterSchemas::new(file_resolution_context.clone()).with_caller_input_records(callers);
    match file_ref_fallback_dir {
        Some(fallback) => schemas.with_file_ref_fallback_dir(fallback),
        None => schemas,
    }
}

/// [`load_authored_schema`] for a passive reader that only types what the
/// schema declares (a pre-flight walk typing shell placeholders): a `$schema`
/// template, which only a slot session can resolve, declares no types here
/// (`Ok(None)`), and its document's own composition reports whatever its
/// slots do.
///
/// ## Errors
///
/// As [`load_authored_schema`], for every other failure.
pub(in crate::composition) fn load_authored_schema_types(
    source: &ResolvedCompositionSource,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    callers: &darkmatter::markdown::compose::CallerInputRecords,
) -> Result<Option<EffectiveSchema>, CompositionError> {
    match authored_schemas(file_ref_fallback_dir, file_resolution_context, callers).effective_for(&source.markdown) {
        Err(SchemaError::UnresolvedSlots(_)) => Ok(None),
        other => other.map_err(|err| {
            schema_error_to_composition_error(&source.resolved_path, err.to_string(), Some(&err))
        }),
    }
}

/// The source document carrying `values` as its frontmatter, for trigger
/// matching and the effective `$schema`. The document keeps its file (so
/// `$path` conditions judge it, and a relative `$schema` resolves from it).
///
/// A `$schema` among `values` is the one composition applies (a caller's
/// override replaces the authored declaration whole, as `md compose` does),
/// so an authored one it replaces is never loaded; `values` without one keep
/// the authored declaration.
fn matching_markdown(
    source: &ResolvedCompositionSource,
    values: &serde_json::Map<String, serde_json::Value>,
) -> darkmatter::markdown::Markdown {
    let mut markdown = source.markdown.clone();
    let authored_schema = source.markdown.frontmatter().as_map().get("$schema").cloned();
    let frontmatter = markdown.frontmatter_mut().as_map_mut();
    frontmatter.clear();
    if let Some(schema) = values.get("$schema").cloned().or(authored_schema) {
        frontmatter.insert("$schema".to_string(), schema);
    }
    for (key, value) in values {
        if key != "$schema" {
            frontmatter.insert(key.clone(), value.clone());
        }
    }
    markdown
}

/// The caller records of raw `set_overrides`, by the rule composition
/// applies when no explicit records were captured.
pub(super) fn override_records(
    set_overrides: Option<&serde_json::Value>,
    context: &biscuit_file::FileResolutionContext,
    launch_area: Option<&std::path::Path>,
) -> darkmatter::markdown::compose::CallerInputRecords {
    darkmatter::markdown::compose::caller_input_records_for_overrides(set_overrides, context, launch_area)
}

/// Outcome of [`pre_validate_schema`].
///
/// The validation runs purely against the effective frontmatter — no
/// shell expansion, no transclusion — so it is safe to call before the
/// pre-flight phase. Invalid optional values are dropped in place; the
/// returned source and overrides reflect the cleaned state. All other
/// schema failures surface as typed [`CompositionError`] variants so the
/// CLI can render Claudine's standard error blocks (and so the
/// interactive collection loop can drive a retry on `MissingProperties`).
#[derive(Debug)]
pub struct PreValidatedSchema {
    /// Source with invalid optional keys removed from frontmatter.
    pub source: ResolvedCompositionSource,
    /// Override map with invalid optional keys removed.
    pub set_overrides: Option<serde_json::Value>,
    /// Optional properties whose value failed pre-validation and were
    /// elided before the run continued. The CLI renders one user-visible
    /// warning per entry so silently dropped values are surfaced.
    pub dropped_optionals: Vec<DroppedOptional>,
}

/// Pre-prepare schema validation of an agent prompt ([`SchemaUse::Prompt`]).
/// Detects missing launch-required properties in
/// the raw frontmatter (plus `set_overrides`) BEFORE Darkmatter's compose
/// pipeline runs, so the CLI can drive interactive collection of those
/// values before the (potentially slow) compose phase begins.
///
/// **Composition-tolerant by design.** Templates (`{{ env.AGENT }}`),
/// transclusions, and sequence overlays can supply or transform values
/// during composition. Surfacing an `Invalid` verdict against a template
/// value would reject prompts whose effective frontmatter is perfectly
/// valid — see `features/2026-05-15-schemas/review-3.md`. Each Invalid
/// problem is checked against the raw value:
///
/// - If the raw value contains template syntax (`{{ ... }}`), the
///   verdict is **deferred** to [`prepare_direct_with_schema`] /
///   [`prepare_inline_with_schema`], which validate the *effective*
///   frontmatter produced by Darkmatter.
/// - Otherwise the verdict is final and surfaces here.
///
/// Invalid optional **non-template** values are dropped from the source
/// and overrides before pre-validation completes (with `tracing::warn!`),
/// so the downstream preflight + prepare pipeline does not re-encounter
/// the same problem.
///
/// Outcome rules:
///
/// - **No `$schema`** → returned unchanged.
/// - **Invalid optional** (non-template) → dropped from source frontmatter
///   and overrides.
/// - **Invalid optional** (template) → returned unchanged; deferred.
/// - **Invalid required** (non-template) → returned as
///   [`CompositionError::SchemaValidation`].
/// - **Invalid required** (template) → returned unchanged; deferred.
/// - **Missing required** (due now: for a prompt, a `required; eager`
///   property) → returned as [`CompositionError::MissingProperties`].
/// - **Schema load failure** → returned as
///   [`CompositionError::SchemaLoad`].
///
/// Whatever the outcome, the schema triggers discovery skipped as invalid
/// are recorded in `trigger_findings` (the invocation's record), never
/// turned into an error.
///
/// ## Errors
///
/// Returns one of the typed `CompositionError` variants listed above when
/// pre-validation cannot proceed. The caller is expected to either render
/// the typed error or drive interactive collection on `MissingProperties`.
pub fn pre_validate_schema(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    trigger_findings: &TriggerFindings,
) -> Result<PreValidatedSchema, CompositionError> {
    pre_validate_schema_for_mode(
        source,
        set_overrides,
        file_ref_fallback_dir,
        file_resolution_context,
        SchemaUse::Prompt,
        trigger_findings,
        None,
    )
}

/// [`pre_validate_schema`] judged for `schema_use`.
///
/// A prompt, in either composition mode, validates at [`SchemaPhase::Launch`]:
/// a missing `required; eager` property is reported (and collected), while
/// eager-only properties remain optional and a missing required-but-not-eager
/// property is deferred to completion. Present values are type-checked at
/// launch. A container keeps the unphased authoring verdict.
///
/// A `$schema` template's `{{ … }}` slots resolve through `slot_session`,
/// the session the launch then composes with ([`super::launch_slot_session`]),
/// so this check reads what the real run reads, under the same
/// `permissions`; with none a template stays unresolved, which is an error.
///
/// ## Errors
///
/// See [`pre_validate_schema`].
pub fn pre_validate_schema_for_mode(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    schema_use: SchemaUse,
    trigger_findings: &TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<PreValidatedSchema, CompositionError> {
    pre_validate_with_origin(
        source,
        set_overrides,
        &std::collections::BTreeSet::new(),
        None,
        file_ref_fallback_dir,
        file_resolution_context,
        schema_use,
        trigger_findings,
        slot_session,
    )
}

/// [`pre_validate_schema_for_mode`] for overrides that carry their origin.
///
/// A data override (a runtime value, never typed by a person) is final, so a
/// value holding `{{` or `$(` is judged rather than deferred to composition.
///
/// `inherited` is the calling scope's live state the document composes over.
/// A value it supplies where the document wrote none (or `null`) is not
/// judged here, missing or typed; composition judges it, naming the parent
/// as its supplier.
///
/// `slot_session` as for [`pre_validate_schema_for_mode`].
///
/// ## Errors
///
/// See [`pre_validate_schema`].
#[allow(clippy::too_many_arguments)]
pub fn pre_validate_layered_for_mode(
    source: &ResolvedCompositionSource,
    overrides: &crate::composition::LayeredOverrides,
    inherited: Option<&crate::composition::InheritedInputs>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    schema_use: SchemaUse,
    trigger_findings: &TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<PreValidatedSchema, CompositionError> {
    pre_validate_with_origin(
        source,
        Some(&overrides.to_value()),
        overrides.data_keys(),
        inherited,
        file_ref_fallback_dir,
        file_resolution_context,
        schema_use,
        trigger_findings,
        slot_session,
    )
}

#[allow(clippy::too_many_arguments)]
fn pre_validate_with_origin(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    data_keys: &std::collections::BTreeSet<String>,
    inherited: Option<&crate::composition::InheritedInputs>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    schema_use: SchemaUse,
    trigger_findings: &TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<PreValidatedSchema, CompositionError> {
    pre_validate_verdict(
        source,
        set_overrides,
        data_keys,
        inherited,
        file_ref_fallback_dir,
        file_resolution_context,
        schema_use,
        trigger_findings,
        slot_session,
    )
    .map_err(|err| prefer_removed_grammar(source, &build_effective_instance(source, set_overrides), err))
}

/// A retired lifecycle spelling is reported by the lifecycle parser, with its
/// replacement, rather than as the schema mismatch it also is: the schema
/// knows only the current grammar, so its verdict on a retired spelling names
/// no migration.
///
/// An action written as a call is likewise reported under its registered
/// code rather than as the `parameters/*` problem the schema's string arm
/// raises for it, so a `prep` caller's handler can match the same code `md`
/// and DMLS report: the parser's own refusal (`expression/malformed`,
/// `lifecycle/invalid-value/call-shape`, a missing or surplus operand,
/// `lifecycle/unknown`, …), else the passive call check's rejection of a
/// lifecycle call ([`super::lifecycle::reject_incompatible_calls`]: an
/// operand of the wrong type, or a nested expression's own code), which `md`
/// also runs before composition. The check runs without a schema, so it
/// rejects only what no declared type could excuse.
fn prefer_removed_grammar(
    source: &ResolvedCompositionSource,
    instance: &serde_json::Value,
    err: CompositionError,
) -> CompositionError {
    if !matches!(err, CompositionError::SchemaValidation { .. }) {
        return err;
    }
    match super::lifecycle::parse_lifecycle_config(instance, &source.resolved_path) {
        Err(removed @ CompositionError::RemovedGrammar { .. }) => removed,
        Err(call @ (CompositionError::LifecycleCall(_) | CompositionError::LifecycleCallRejected { .. })) => call,
        Err(unknown @ CompositionError::LifecycleUnknownVerb { .. }) if names_an_unknown_call(instance, &unknown) => {
            unknown
        }
        Ok(lifecycle) => match super::lifecycle::reject_incompatible_calls(
            instance,
            &lifecycle,
            &source.resolved_path,
            Some(&source.original_text),
            None,
        ) {
            Err(rejected @ CompositionError::LifecycleCallRejected { .. }) => rejected,
            _ => err,
        },
        _ => err,
    }
}

/// Whether `unknown` names the verb of an action written as a call: the
/// value at its property is a string other than the bare verb. A bare verb
/// or a mapping key stays the schema's finding, as it was before calls.
fn names_an_unknown_call(instance: &serde_json::Value, unknown: &CompositionError) -> bool {
    let CompositionError::LifecycleUnknownVerb { property, verb, .. } = unknown else {
        return false;
    };
    let mut value = Some(instance);
    for segment in property.split('.') {
        let mut parts = segment.split('[');
        let key = parts.next().unwrap_or_default();
        value = value.and_then(|value| value.get(key));
        for index in parts {
            let index = index.trim_end_matches(']').parse::<usize>().ok();
            value = value.zip(index).and_then(|(value, index)| value.get(index));
        }
    }
    value.and_then(serde_json::Value::as_str).is_some_and(|text| text.trim() != verb && text.contains('('))
}

#[allow(clippy::too_many_arguments)]
fn pre_validate_verdict(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    data_keys: &std::collections::BTreeSet<String>,
    inherited: Option<&crate::composition::InheritedInputs>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    schema_use: SchemaUse,
    trigger_findings: &TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<PreValidatedSchema, CompositionError> {
    let phase = schema_use.phase();

    // First pass: drop non-template invalid optionals so the prepare-time
    // pipeline (and the preflight Darkmatter pass) sees a clean slate.
    // One discovery serves both passes; each pass still matches and prepares
    // against its own values and caller records.
    let mut schemas = discover_schema_owner(
        source,
        file_ref_fallback_dir,
        file_resolution_context,
        trigger_findings,
    )?;
    if let Some(session) = slot_session {
        schemas = schemas.with_slot_session(std::sync::Arc::clone(session));
    }
    let original_callers = override_records(set_overrides, file_resolution_context, file_ref_fallback_dir);
    let schemas = schemas.with_caller_input_records(&original_callers);
    let (source, set_overrides, dropped_optionals) = drop_invalid_optionals_with_schemas(
        source.clone(),
        set_overrides.cloned(),
        data_keys,
        &schemas,
    );

    // Deferral is decided on the raw values, where a stored literal token is
    // visibly data; validation judges the text composition will read.
    let raw_instance = build_effective_instance(&source, set_overrides.as_ref());
    let callers = override_records(set_overrides.as_ref(), file_resolution_context, file_ref_fallback_dir);
    let schemas = schemas.with_caller_input_records(&callers);
    let effective = match prepare_effective_schema(&source, Some(&raw_instance), &schemas) {
        Ok(Some(e)) => e,
        // No authored `$schema` and no matching trigger: nothing to judge.
        Ok(None) => {
            return Ok(PreValidatedSchema {
                source,
                set_overrides,
                dropped_optionals,
            });
        }
        Err(err) => return Err(err),
    };
    let document_keys = document_authored_keys(
        &source,
        &override_keys(set_overrides.as_ref()),
        inherited,
    );
    let (instance, report) = validate_authored_values(&source, &effective, &raw_instance, schema_use, &document_keys)?;
    if report.valid {
        return Ok(PreValidatedSchema {
            source,
            set_overrides,
            dropped_optionals,
        });
    }

    let caller_resolved_eager_files =
        caller_resolved_file_properties(
            &report.problems,
            set_overrides.as_ref(),
            file_ref_fallback_dir,
            file_resolution_context,
        );

    // Filter problems composition-tolerantly: drop Invalid/Type verdicts
    // whose raw value at the problem's path contains template syntax, because
    // Darkmatter may resolve them to valid values during composition. A caller-originated
    // eager file likewise keeps its launch-area provenance only in canonical
    // preparation, but only after the literal reference resolves there. An
    // unresolved partial must remain visible so the CLI can offer completion.
    // Missing verdicts are composition-independent (no template or provenance
    // can conjure a key absent from both raw frontmatter and overrides),
    // except for a value the inherited state supplies beneath the document.
    let inherited_instance = inherited.map(|inherited| instance_over_inherited(&source, set_overrides.as_ref(), inherited));
    let composition_independent: Vec<_> = report
        .problems
        .iter()
        .filter(|p| !takes_inherited(p, &raw_instance, inherited_instance.as_ref()))
        .filter(|p| {
            let caller_resolved = !matches!(p.kind, ValidationProblemKind::Missing)
                && top_level_pointer_segment(&p.path)
                    .is_some_and(|name| caller_resolved_eager_files.contains(&name));
            !caller_resolved
                && !is_nested_caller_file_verdict(p, set_overrides.as_ref())
                && is_composition_independent(p, &raw_instance, data_keys, &report.deferred)
        })
        .cloned()
        .collect();

    if composition_independent.is_empty() {
        return Ok(PreValidatedSchema {
            source,
            set_overrides,
            dropped_optionals,
        });
    }

    let categorized = categorize_problems(&composition_independent, Some(&effective), phase);
    if !categorized.invalid_required.is_empty() {
        // A provided `file(match)` partial that failed existence resolution is
        // surfaced as the typed `UnresolvedFileReference` so the CLI can offer
        // a glob+substring confirmation/chooser, rather than the generic
        // wrong-type schema error.
        if let Some(err) = classify_unresolved_file_reference(
            &source.resolved_path,
            &categorized.invalid_required,
            Some(&effective),
            &instance,
        ) {
            return Err(err);
        }
        return Err(build_schema_validation_error(
            &source.resolved_path,
            &categorized.invalid_required,
        ));
    }
    if !categorized.invalid_optional.is_empty() {
        // Offer interactive resolution for a provided optional file partial
        // before falling back to the generic schema error.
        if let Some(err) = classify_unresolved_file_reference(
            &source.resolved_path,
            &categorized.invalid_optional,
            Some(&effective),
            &instance,
        ) {
            return Err(err);
        }
        return Err(build_schema_validation_error(
            &source.resolved_path,
            &categorized.invalid_optional,
        ));
    }
    if !categorized.missing_required.is_empty() {
        return Err(build_missing_properties_error(
            &source,
            &categorized.missing_required,
            &categorized.pointer_paths,
        ));
    }
    // Fall-through: only categories we couldn't act on remain. Surface a
    // generic SchemaValidation so the user still sees the failure.
    Err(CompositionError::SchemaValidation {
        source_path: source.resolved_path.clone(),
        message: "schema validation failed".to_string(),
        problems: composition_independent
            .iter()
            .map(|p| p.path.clone())
            .collect(),
        failures: translate::resolution_failures(&composition_independent),
        violations: composition_independent,
    })
}

pub(super) fn build_effective_instance(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
) -> serde_json::Value {
    let mut map: serde_json::Map<String, serde_json::Value> = source
        .markdown
        .frontmatter()
        .as_map()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if let Some(serde_json::Value::Object(overrides)) = set_overrides {
        for (k, v) in overrides {
            map.insert(k.clone(), v.clone());
        }
    }
    serde_json::Value::Object(map)
}

/// Whether the value `problem` judges is one composition takes from inherited
/// state: absent or `null` in `raw` (the document under its overrides) and
/// non-null in `inherited_instance` ([`instance_over_inherited`]). Composition
/// judges it, naming the parent as its supplier.
fn takes_inherited(
    problem: &ValidationProblem,
    raw: &serde_json::Value,
    inherited_instance: Option<&serde_json::Value>,
) -> bool {
    // A missing property's `path` is its parent object; the judged value is
    // the property below it.
    let pointer = match (&problem.kind, &problem.property) {
        (ValidationProblemKind::Missing, Some(property)) => {
            format!("{}/{}", problem.path, property.replace('~', "~0").replace('/', "~1"))
        }
        _ => problem.path.clone(),
    };
    inherited_instance.and_then(|instance| instance.pointer(&pointer)).is_some_and(|value| !value.is_null())
        && raw.pointer(&pointer).is_none_or(serde_json::Value::is_null)
}

/// [`build_effective_instance`] with the calling scope's live state beneath
/// the document's own values, merged as composition merges it.
fn instance_over_inherited(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    inherited: &crate::composition::InheritedInputs,
) -> serde_json::Value {
    let authored = build_effective_instance(source, None);
    let merged = darkmatter::markdown::compose::inherit_beneath(&authored, &serde_json::Value::Object(inherited.values.as_ref().clone()));
    let mut map = merged.as_object().cloned().unwrap_or_default();
    if let Some(serde_json::Value::Object(overrides)) = set_overrides {
        map.extend(overrides.clone());
    }
    serde_json::Value::Object(map)
}

/// Darkmatter decodes stored literal tokens itself so it never defers them
/// as templates. Both the early launch check and passive fallback use this
/// representation and normalize schema-defined file arrays before judging.
///
/// A prompt is judged by its launch verdict, where a placeholder among
/// `document_keys` (the keys whose value the document wrote) counts as
/// absent; `effective` was prepared from the values as written, so dropping a
/// placeholder never selects a different trigger.
fn validate_authored_values(
    source: &ResolvedCompositionSource,
    effective: &EffectiveSchema,
    authored: &serde_json::Value,
    schema_use: SchemaUse,
    document_keys: &std::collections::BTreeSet<String>,
) -> Result<(serde_json::Value, ValidationReport), CompositionError> {
    let mut instance = authored.clone();
    normalize_file_array_values(&mut instance, Some(effective));
    let report = match schema_use {
        SchemaUse::Prompt => effective
            .validate_prompt_launch(&instance, document_keys, &PositionMap::new())
            .map(|launch| launch.report),
        SchemaUse::Container => effective.validate_stored(&instance, &PositionMap::new(), None),
    }
    .map_err(|error| schema_error_to_composition_error(&source.resolved_path, error.to_string(), Some(&error)))?;
    Ok((instance, report))
}

/// Normalize scalar string values into single-element arrays for `file[]`
/// schema properties.
///
/// This lets `attachments=everywhere` (parsed as a string) be treated as
/// single-element intent for a `file[]` property, matching the shorthand
/// behavior users expect and ensuring the value reaches the file-reference
/// classifier instead of failing with a type error.
fn normalize_file_array_values(
    instance: &mut serde_json::Value,
    effective: Option<&EffectiveSchema>,
) {
    let serde_json::Value::Object(map) = instance else {
        return;
    };
    let shape = match effective {
        Some(e) => match e.simplified.as_ref() {
            Some(SchemaRoot::Single(s)) => Some(s),
            _ => None,
        },
        _ => None,
    };
    let Some(shape) = shape else {
        return;
    };
    for (name, _atom) in shape.properties.iter().filter_map(|(n, def)| {
        match def {
            PropertyDef::Single(a) if a.is_array && matches!(a.ty, TypeExpr::Primitive(SimplifiedType::File)) => Some((n, a)),
            _ => None,
        }
    }) {
        let Some(value) = map.get_mut(name) else {
            continue;
        };
        if value.is_string() {
            *value = serde_json::Value::Array(vec![value.take()]);
        }
    }
}

/// Pre-scrub helper that drops invalid optional values from raw
/// frontmatter and overrides.
///
/// **Composition-tolerant.** Only drops values that are *definitely*
/// invalid: scalar literals whose runtime type does not match the schema
/// (e.g. `count: "not-a-number"` against `number`). Values containing
/// template syntax (`{{ ... }}`) are left in place, because Darkmatter's
/// compose pipeline can transform them into valid values during the
/// effective-frontmatter pass. Final validation of templated values
/// happens in [`prepare_direct_with_schema`] /
/// [`prepare_inline_with_schema`], which can still drop and retry against
/// the composed frontmatter.
///
/// Retained as a building block for [`pre_validate_schema`] and for
/// callers (notably `sequence`) that want to scrub doc-wide invalid
/// optionals before per-step validation. Skipped schema triggers are
/// recorded in `trigger_findings`, as by [`pre_validate_schema`].
pub fn drop_invalid_optionals(
    source: ResolvedCompositionSource,
    set_overrides: Option<serde_json::Value>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    trigger_findings: &TriggerFindings,
) -> (
    ResolvedCompositionSource,
    Option<serde_json::Value>,
    Vec<DroppedOptional>,
) {
    // A failed scan is left to the prepare-time validator to report.
    let Ok(schemas) = discover_schema_owner(
        &source,
        file_ref_fallback_dir,
        file_resolution_context,
        trigger_findings,
    ) else {
        return (source, set_overrides, Vec::new());
    };
    let callers = override_records(set_overrides.as_ref(), file_resolution_context, file_ref_fallback_dir);
    let schemas = schemas.with_caller_input_records(&callers);
    drop_invalid_optionals_with_schemas(
        source,
        set_overrides,
        &std::collections::BTreeSet::new(),
        &schemas,
    )
}

/// [`drop_invalid_optionals`] against an already discovered owner whose caller
/// records match `set_overrides`; the overrides named in `data_keys` are
/// data: final values, dropped when invalid whatever text they hold.
fn drop_invalid_optionals_with_schemas(
    mut source: ResolvedCompositionSource,
    mut set_overrides: Option<serde_json::Value>,
    data_keys: &std::collections::BTreeSet<String>,
    schemas: &DarkmatterSchemas,
) -> (
    ResolvedCompositionSource,
    Option<serde_json::Value>,
    Vec<DroppedOptional>,
) {
    let mut dropped: Vec<DroppedOptional> = Vec::new();
    let serde_json::Value::Object(instance) = build_effective_instance(&source, set_overrides.as_ref())
    else {
        return (source, set_overrides, dropped);
    };
    let effective = match prepare_effective_schema(
        &source,
        Some(&serde_json::Value::Object(instance.clone())),
        schemas,
    ) {
        Ok(Some(e)) => e,
        // No schema applies, or it cannot be prepared: the prepare-time
        // validator reports a failure.
        Ok(None) | Err(_) => return (source, set_overrides, dropped),
    };

    // Judged on the stored tokens' text, never deferred as a template; only
    // a judgment is made here, and the source handed on keeps its tokens.
    let report = match effective.validate_stored(
        &serde_json::Value::Object(instance.clone()),
        &PositionMap::new(),
        None,
    ) {
        Ok(report) => report,
        // Unphased validation projects nothing, so it cannot fail.
        Err(_) => return (source, set_overrides, dropped),
    };
    if report.valid {
        return (source, set_overrides, dropped);
    }

    let shape: Option<&SchemaShape> = match effective.simplified.as_ref() {
        Some(SchemaRoot::Single(s)) => Some(s),
        _ => None,
    };

    // Keep the first validator verdict per property through the drop boundary.
    let mut to_drop: Vec<(String, &ValidationProblem)> = Vec::new();
    for problem in &report.problems {
        match problem.kind {
            ValidationProblemKind::Type | ValidationProblemKind::Invalid => {
                let Some(name) = top_level_pointer_segment(&problem.path) else {
                    continue;
                };
                // A Claudine control is never cleaned away: an invalid one
                // blocks the launch instead of running without it.
                if bundle::is_claudine_owned(&effective, &name) {
                    continue;
                }
                // Composition reads this file from the caller's origin, and
                // refuses it there if it is missing.
                if is_nested_caller_file_verdict(problem, set_overrides.as_ref()) {
                    continue;
                }
                if is_required(shape, &name) {
                    continue;
                }
                if is_eager(shape, &name) {
                    continue;
                }
                // Composition-tolerant: skip values that look templated,
                // because Darkmatter may produce a valid value during
                // composition. The prepare-time validator will run
                // drop-and-retry against the composed value if it is
                // genuinely invalid.
                if !data_keys.contains(&name) && value_needs_composition(instance.get(&name)) {
                    continue;
                }
                if !to_drop.iter().any(|(n, _)| n == &name) {
                    to_drop.push((name, problem));
                }
            }
            // Missing → required gap surfaced later. Invalid optional
            // missing is impossible by definition.
            ValidationProblemKind::Missing => {}
        }
    }

    if to_drop.is_empty() {
        return (source, set_overrides, dropped);
    }

    let overridden = |name: &str| {
        set_overrides.as_ref().and_then(serde_json::Value::as_object).is_some_and(|map| map.contains_key(name))
    };
    let fm = source.markdown.frontmatter_mut().as_map_mut();
    for (name, problem) in &to_drop {
        // A supplied value was judged, not the document's value it displaced:
        // that one is removed too, but only the override's drop is reported.
        if fm.shift_remove(name).is_some() && !overridden(name) {
            tracing::warn!(
                property = %name,
                "dropping optional schema property with invalid value (pre-preflight)",
            );
            dropped.push(dropped_optional(name.clone(), DroppedOptionalSource::Frontmatter, DroppedOptionalStage::PreValidation, problem));
        }
    }

    if let Some(serde_json::Value::Object(map)) = &mut set_overrides {
        for (name, problem) in &to_drop {
            if map.remove(name).is_some() {
                tracing::warn!(
                    property = %name,
                    "dropping optional schema override with invalid value (pre-preflight)",
                );
                dropped.push(dropped_optional(name.clone(), DroppedOptionalSource::Override, DroppedOptionalStage::PreValidation, problem));
            }
        }
    }

    (source, set_overrides, dropped)
}

/// Whether `problem` is a file verdict on a string inside an object a caller
/// supplied.
///
/// This validator judges such a value from the document's directory. Composition
/// projects it from the caller's origin, whichever schema shape holds it, and only
/// that verdict names the right base. So a launch leaves it to composition rather
/// than refusing a file composition accepts, or dropping an optional object whose
/// file composition would refuse. A top-level string or list of strings is
/// judged by [`caller_resolved_file_properties`] instead, which keeps its
/// interactive completion.
pub(super) fn is_nested_caller_file_verdict(
    problem: &ValidationProblem,
    overrides: Option<&serde_json::Value>,
) -> bool {
    fn holds_object(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Object(_) => true,
            serde_json::Value::Array(items) => items.iter().any(holds_object),
            _ => false,
        }
    }
    matches!(problem.code, ValidationProblemCode::InvalidFileReference)
        && overrides.is_some_and(|overrides| {
            overrides.pointer(&problem.path).is_some_and(serde_json::Value::is_string)
                && top_level_pointer_segment(&problem.path)
                    .and_then(|name| overrides.get(&name))
                    .is_some_and(holds_object)
        })
}

/// The caller overrides whose file-reference verdict is about the wrong base:
/// the top-level property of a string or list resolving from the caller's launch
/// area, and the JSON pointer of such a file inside a supplied object.
///
/// The validator judges every value from the document's directory; a caller
/// value resolves from where the caller launched, so such a verdict is about
/// the wrong base and must not be shown or enforced as invalid.
pub(super) fn caller_resolved_file_properties(
    problems: &[ValidationProblem],
    overrides: Option<&serde_json::Value>,
    launch_area: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> std::collections::HashSet<String> {
    let Some((launch_area, whole)) = launch_area.zip(overrides) else {
        return std::collections::HashSet::new();
    };
    let Some(overrides) = whole.as_object() else {
        return std::collections::HashSet::new();
    };
    // The caller launched there, so the launch area is trusted even when the
    // document's own tree does not contain it.
    let launch_context = file_resolution_context.for_trusted_external_cwd(launch_area);
    problems
        .iter()
        .filter(|problem| matches!(problem.code, ValidationProblemCode::InvalidFileReference))
        .filter_map(|problem| {
            if is_nested_caller_file_verdict(problem, Some(whole)) {
                let value = whole.pointer(&problem.path)?;
                return file_override_resolves_from(value, &launch_context).then(|| problem.path.clone());
            }
            let property = top_level_pointer_segment(&problem.path)?;
            overrides
                .get(&property)
                .is_some_and(|value| file_override_resolves_from(value, &launch_context))
                .then_some(property)
        })
        .collect()
}

fn file_override_resolves_from(
    value: &serde_json::Value,
    context: &biscuit_file::FileResolutionContext,
) -> bool {
    match value {
        serde_json::Value::String(raw) => biscuit_file::FileReference::new(raw)
            .and_then(|reference| reference.resolve_in_context(context))
            .is_ok_and(|resolved| resolved.is_some()),
        serde_json::Value::Array(values) => {
            !values.is_empty() && values.iter().all(|value| file_override_resolves_from(value, context))
        }
        _ => false,
    }
}

/// Whether a validation problem stands regardless of composition.
///
/// `Missing` always stands: no template can conjure a key absent from both raw
/// frontmatter and overrides. `Type`/`Invalid` stand unless Darkmatter's
/// [`awaits_rendering`](darkmatter::markdown::schemas::awaits_rendering) says
/// rendering could settle them: the value at the problem's own path (its
/// nearest existing ancestor when absent) holds template or shell syntax the
/// schema did not already accept as `deferred` (`deferred`, from the report)
/// and no malformed template, and the problem is not an unknown or missing
/// key on a collection. A
/// literal sibling of a template always stands. A property named in `data_keys`
/// is data and always stands. Shared by the pre-validator and root-union arm
/// selection so both judge arms by the same rule.
pub(super) fn is_composition_independent(
    problem: &ValidationProblem,
    instance: &serde_json::Value,
    data_keys: &std::collections::BTreeSet<String>,
    deferred: &[String],
) -> bool {
    match problem.kind {
        ValidationProblemKind::Missing => true,
        ValidationProblemKind::Type | ValidationProblemKind::Invalid => {
            let Some(name) = top_level_pointer_segment(&problem.path) else {
                return true;
            };
            // A malformed `{{ … }}` span can never render into a valid
            // value, so its problem stands, as plain validation reports it.
            let holds = |text: &str| {
                darkmatter::markdown::literal_token::holds_pending_syntax(text)
                    && !darkmatter::markdown::compose::expression::is_malformed_template(text)
            };
            data_keys.contains(&name)
                || !simplified_schema::authored_node_at(instance, &problem.path)
                    .is_some_and(|(pointer, node)| {
                        darkmatter::markdown::schemas::awaits_rendering(problem, node, &pointer, deferred, &holds)
                    })
        }
    }
}

/// Returns `true` when `value` contains a Darkmatter template marker
/// (`{{ ... }}`) or a frontmatter shell expression (`$(...)`) somewhere
/// in any string descendant. Pre-validation must not drop or invalidate
/// such values, because composition (template interpolation and shell
/// expansion) may transform them into valid frontmatter. A stored literal
/// token is data, never pending.
fn value_needs_composition(value: Option<&serde_json::Value>) -> bool {
    let Some(value) = value else { return false };
    match value {
        serde_json::Value::String(s) => darkmatter::markdown::literal_token::holds_pending_syntax(s),
        serde_json::Value::Array(items) => items.iter().any(|v| value_needs_composition(Some(v))),
        serde_json::Value::Object(map) => map.values().any(|v| value_needs_composition(Some(v))),
        _ => false,
    }
}

fn top_level_pointer_segment(pointer: &str) -> Option<String> {
    let stripped = pointer.strip_prefix('/')?;
    let first = stripped.split('/').next()?;
    if first.is_empty() {
        return None;
    }
    Some(first.replace("~1", "/").replace("~0", "~"))
}


#[cfg(test)]
mod tests;
#[cfg(test)]
mod defaults_tests;
