use super::*;
use super::supplied::rebase_caller_file_problems;

pub(in crate::composition) fn schema_error_to_composition_error(
    source_path: &std::path::Path,
    fallback_message: String,
    schema_error: Option<&SchemaError>,
) -> CompositionError {
    // Grammar/Convert attach a synthetic name (`<root>`, `<arm[N]>`) for purely
    // structural failures; only a real, user-addressable property is worth
    // surfacing as scope.
    fn real_property(name: &str) -> Option<String> {
        (!name.starts_with('<')).then(|| name.to_string())
    }

    let diagnostics = schema_error.and_then(|error| {
        darkmatter::markdown::compose::report_diagnostics::schema_error_diagnostics(error, source_path)
    }).unwrap_or_default();
    match schema_error {
        Some(SchemaError::Grammar {
            property,
            message,
            span,
            ..
        }) => CompositionError::SchemaParse {
            diagnostics: diagnostics.clone(),
            source_path: source_path.to_path_buf(),
            property: real_property(property),
            message: message.clone(),
            span: Some(span.clone()),
        },
        Some(SchemaError::Convert { property, message, .. }) => CompositionError::SchemaParse {
            diagnostics: diagnostics.clone(),
            source_path: source_path.to_path_buf(),
            property: real_property(property),
            message: message.clone(),
            span: None,
        },
        Some(error @ SchemaError::SlotResolution(_)) => {
            let slots = darkmatter::markdown::compose::report_diagnostics::template_diagnostics(error, source_path)
                .unwrap_or_default();
            CompositionError::SchemaSlotFailed {
                source_path: source_path.to_path_buf(),
                slot_code: slots.first().map_or_else(
                    || darkmatter::markdown::schemas::slots::codes::SLOT_FAILED_CODE.to_string(),
                    |record| record.code.clone(),
                ),
                message: fallback_message,
                slots,
            }
        }
        Some(SchemaError::FrontmatterShape { message }) => CompositionError::SchemaParse {
            diagnostics: diagnostics.clone(),
            source_path: source_path.to_path_buf(),
            property: None,
            message: message.clone(),
            span: None,
        },
        _ => CompositionError::SchemaLoad {
            diagnostics: diagnostics.clone(),
            source_path: source_path.to_path_buf(),
            message: fallback_message,
        },
    }
}

/// The session a failed composition's schema is reloaded through, to
/// classify its problems: the launch's, else one deciding by the same
/// configuration (the composition's own was its request's), so a `$schema`
/// template resolves here as it did there instead of reading as unresolved.
fn classification_slot_session(
    options: &PrepareOptions,
) -> Option<std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>> {
    options.slot_session.clone().or_else(|| {
        // A dry run's classification reads the slot sources its passes
        // already read.
        let passive = options.passive.clone().or_else(crate::composition::passive_scope::current);
        crate::composition::slot_session_observing(
            options.invocation_context.as_ref(),
            &options.file_resolution_context,
            None,
            passive.as_ref().map(darkmatter::markdown::compose::passive::PassiveSession::observations),
        )
        .ok()
    })
}

pub(super) fn handle_compose_error(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: &PrepareMode<'_>,
    err: CompositionError,
    dropped: &mut Vec<DroppedOptional>,
) -> Result<PreparedComposition, CompositionError> {
    let CompositionError::ComposeFailed(markdown_err) = err else {
        return Err(err);
    };

    match markdown_err {
        MarkdownError::SchemaValidationFailed {
            problems,
            summary,
            source: schema_source,
            ..
        } => translate_schema_failure(
            source,
            options,
            mode,
            problems,
            summary,
            schema_source,
            dropped,
        ),
        other => Err(CompositionError::ComposeFailed(other)),
    }
}

pub(super) fn translate_schema_failure(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: &PrepareMode<'_>,
    mut problems: Vec<ValidationProblem>,
    summary: String,
    schema_source: Option<Box<dyn std::error::Error + Send + Sync + 'static>>,
    dropped: &mut Vec<DroppedOptional>,
) -> Result<PreparedComposition, CompositionError> {
    // Empty problems list signals a preparation failure: either a *parse* error
    // in the schema body, or a *reference-resolution* failure. The typed
    // `SchemaError` carried on the source distinguishes them — a grammar/convert/
    // shape error is a body-syntax problem (`SchemaParse`, with constraint-grammar
    // remediation), whereas a missing file / remote URL / ambiguous reference is a
    // resolution failure (`SchemaLoad`, with path remediation). Without a typed
    // cause, fall back to `SchemaLoad`.
    if problems.is_empty() {
        let typed = schema_source
            .as_deref()
            .and_then(|err| err.downcast_ref::<SchemaError>());
        return Err(schema_error_to_composition_error(
            &source.resolved_path,
            summary,
            typed,
        ));
    }

    // Caller-file projection failures already carry the immutable authoring
    // context and candidate evidence that the machine diagnostic needs. Keep
    // the typed Darkmatter problem intact instead of reducing it to pointer
    // strings in `SchemaValidation`.
    if problems.iter().any(|problem| problem.caller_file.is_some()) {
        return Err(CompositionError::ComposeFailed(
            MarkdownError::SchemaValidationFailed {
                path: source.resolved_path.clone(),
                problems,
                summary,
                description: None,
                source: None,
                expression_origins: Default::default(),
            },
        ));
    }

    // Darkmatter names the base it resolved from, which for a caller value can
    // be the document's directory; report the caller's instead (R4).
    rebase_caller_file_problems(&mut problems, &options.compose_caller_records());
    let snapshot = build_effective_instance(source, options.set_overrides.as_ref());
    let slot_session = classification_slot_session(&options);
    let effective = load_effective_schema(
        source,
        Some(&snapshot),
        options.file_ref_fallback_dir.as_deref(),
        &options.file_resolution_context,
        &options.schema_caller_records(),
        &options.trigger_findings(),
        slot_session.as_ref(),
    )?;
    let schema_use = mode.schema_use();
    let phase = schema_use.phase();
    let mut categorized = categorize_problems(&problems, effective.as_ref(), phase);
    if schema_use == SchemaUse::Container {
        // A container fills a required property its own expression left
        // `null` before it runs, through interactive collection; see
        // `promote_null_required_to_missing`. A prompt's compose-time verdict
        // already treats the document's own `null` as a placeholder.
        promote_null_required_to_missing(&mut categorized, effective.as_ref(), None);
    }

    if !categorized.invalid_required.is_empty() {
        return Err(build_schema_validation_error(
            &source.resolved_path,
            &categorized.invalid_required,
        ));
    }

    if !categorized.invalid_optional.is_empty() {
        let droppable =
            filter_droppable_invalid_optionals(&categorized.invalid_optional, effective.as_ref());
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
        // Drop invalid optionals from a clone of the source AND from the
        // run's `set_overrides` map. Source-only removal is not enough:
        // overrides land on top of frontmatter during compose, so a bad
        // `key=value` or `--set` value would otherwise re-fail validation.
        // Retry the prepare step exactly once. If composition still fails,
        // fall through to surface the residual problem (likely a missing
        // required property).
        let (retry_source, source_drops) = source_with_dropped_optionals(source, &droppable);
        let (retry_options, override_drops) =
            options_with_dropped_optionals(options.clone(), &droppable);
        dropped.extend(without_displaced(source_drops, &override_drops));
        dropped.extend(override_drops);
        return match run_prepare(&retry_source, retry_options, mode) {
            Ok(prepared) => Ok(prepared),
            Err(retry_err) => {
                handle_retry_error(
                    source,
                    retry_err,
                    options.file_ref_fallback_dir.as_deref(),
                    &options.file_resolution_context,
                    &options.compose_caller_records(),
                    phase,
                    &options.trigger_findings(),
                    slot_session.as_ref(),
                )
            }
        };
    }

    if !categorized.missing_required.is_empty() {
        return Err(build_missing_properties_error(
            source,
            &categorized.missing_required,
            &categorized.pointer_paths,
        ));
    }

    // Fall-through: problems list contained only categories we couldn't
    // act on (e.g. arm-index union problems with no `kind` mapping). Surface
    // a generic SchemaValidation so the user still sees the failure.
    Err(CompositionError::SchemaValidation {
        source_path: source.resolved_path.clone(),
        message: summary,
        problems: problems.iter().map(|p| p.path.clone()).collect(),
        failures: resolution_failures(&problems),
        violations: problems,
    })
}

/// For a dry run, what a refusal of `problems` for an invalid required value
/// leaves of them: the paths of the required problems the run's error lists,
/// and a drop for each invalid optional beside them that the run drops once
/// the required value is fixed ([`translate_schema_failure`] refuses before
/// it drops). `None` when no invalid required value refuses them.
pub(super) fn refusal_beside_optionals(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    mode: &PrepareMode<'_>,
    problems: &[ValidationProblem],
) -> Option<(Vec<String>, Vec<DroppedOptional>)> {
    if problems.iter().any(|problem| problem.caller_file.is_some()) {
        return None;
    }
    let snapshot = build_effective_instance(source, options.set_overrides.as_ref());
    let slot_session = classification_slot_session(options);
    let effective = load_effective_schema(
        source,
        Some(&snapshot),
        options.file_ref_fallback_dir.as_deref(),
        &options.file_resolution_context,
        &options.schema_caller_records(),
        &options.trigger_findings(),
        slot_session.as_ref(),
    )
    .ok()?;
    let schema_use = mode.schema_use();
    let mut categorized = categorize_problems(problems, effective.as_ref(), schema_use.phase());
    if schema_use == SchemaUse::Container {
        promote_null_required_to_missing(&mut categorized, effective.as_ref(), None);
    }
    if categorized.invalid_required.is_empty() {
        return None;
    }
    let droppable = filter_droppable_invalid_optionals(&categorized.invalid_optional, effective.as_ref());
    let (_, source_drops) = source_with_dropped_optionals(source, &droppable);
    let (_, override_drops) = options_with_dropped_optionals(options.clone(), &droppable);
    let mut drops = without_displaced(source_drops, &override_drops);
    drops.extend(override_drops);
    Some((categorized.invalid_required.iter().map(|problem| problem.path.clone()).collect(), drops))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_retry_error(
    source: &ResolvedCompositionSource,
    err: CompositionError,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    caller_input_records: &darkmatter::markdown::compose::CallerInputRecords,
    phase: Option<SchemaPhase>,
    trigger_findings: &super::TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<PreparedComposition, CompositionError> {
    let CompositionError::ComposeFailed(MarkdownError::SchemaValidationFailed {
        mut problems,
        summary,
        ..
    }) = err
    else {
        return Err(err);
    };
    rebase_caller_file_problems(&mut problems, caller_input_records);

    let effective = load_effective_schema(
        source,
        None,
        file_ref_fallback_dir,
        file_resolution_context,
        caller_input_records,
        trigger_findings,
        slot_session,
    )?;
    let categorized = categorize_problems(&problems, effective.as_ref(), phase);

    if !categorized.invalid_required.is_empty() {
        return Err(build_schema_validation_error(
            &source.resolved_path,
            &categorized.invalid_required,
        ));
    }

    if !categorized.missing_required.is_empty() {
        return Err(build_missing_properties_error(
            source,
            &categorized.missing_required,
            &categorized.pointer_paths,
        ));
    }

    Err(CompositionError::SchemaValidation {
        source_path: source.resolved_path.clone(),
        message: summary,
        problems: problems.iter().map(|p| p.path.clone()).collect(),
        failures: resolution_failures(&problems),
        violations: problems,
    })
}

/// Validate `prepared.effective_frontmatter` after Darkmatter composition
/// (including frontmatter shell expansion) has finished, and apply the
/// same typed error / drop-and-retry rules as the prepare-time validator.
///
/// Darkmatter's compose pipeline runs schema validation AFTER frontmatter
/// interpolation but BEFORE frontmatter shell expansion (see
/// `darkmatter::markdown::compose::schema_validation`). Values produced by
/// `$(...)` expressions therefore never satisfy or violate the schema
/// during compose itself. This step closes that gap: it validates the
/// final effective frontmatter against the resolved schema and:
///
/// - Returns [`CompositionError::SchemaValidation`] if a required value
///   is now invalid (e.g. shell command produced bad output).
/// - Returns [`CompositionError::MissingProperties`] if a required value
///   is now missing (e.g. shell command emitted empty string and the
///   schema required a non-empty value).
/// - Drops invalid optionals from `effective_frontmatter` in place,
///   tracks each as a [`DroppedOptional`] tagged
///   [`DroppedOptionalStage::PostShellExpansion`].
pub(super) fn build_schema_validation_error(
    source_path: &std::path::Path,
    invalid: &[ValidationProblem],
) -> CompositionError {
    let message = invalid
        .iter()
        .map(|p| {
            if p.path.is_empty() {
                p.message.clone()
            } else {
                format!("{}: {}", p.path, p.message)
            }
        })
        .collect::<Vec<_>>()
        .join("; ");
    let problems = invalid.iter().map(|p| p.path.clone()).collect();
    CompositionError::SchemaValidation {
        source_path: source_path.to_path_buf(),
        message,
        problems,
        failures: resolution_failures(invalid),
        violations: invalid.to_vec(),
    }
}

/// The resolution failure class of each file-reference problem, in order.
pub(super) fn resolution_failures(problems: &[ValidationProblem]) -> Vec<biscuit_file::ResolutionFailure> {
    problems
        .iter()
        .filter_map(|problem| problem.file_reference.as_ref())
        .map(simplified_schema::FileReferenceDiagnostic::resolution_failure)
        .collect()
}

pub(super) fn build_missing_properties_error(
    source: &ResolvedCompositionSource,
    missing: &[MissingProperty],
    pointer_paths: &[String],
) -> CompositionError {
    let frontmatter_description = source
        .markdown
        .frontmatter()
        .as_map()
        .get("description")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    CompositionError::MissingProperties {
        source_path: source.resolved_path.clone(),
        missing: missing.to_vec(),
        frontmatter_description,
        pointer_paths: pointer_paths.to_vec(),
    }
}

/// Why a property was dropped, in the validator's own words.
pub(super) fn drop_reason(problem: &ValidationProblem) -> String {
    problem.validator_words().to_string()
}

/// Where the problem lies inside the dropped value, since the drop itself
/// names only the property: the refused member (`/content_policy/1`), or the
/// key a key problem names. A key problem's own path is the object that owns
/// the key, so its key is appended (`/settings/keeep`).
pub(super) fn drop_pointer(problem: &ValidationProblem) -> Option<String> {
    let names_key = problem.property.is_some() || problem.offending_property.is_some();
    (names_key || problem.instance_path.segments().len() > 1)
        .then(|| darkmatter::user_events::document_schema::property_pointer(problem))
}

/// The SimplifiedSchema keyword whose refusal dropped a property.
pub(super) fn drop_keyword(problem: &ValidationProblem) -> Option<Box<simplified_schema::KeywordFault>> {
    match &problem.evidence {
        Some(simplified_schema::ValidationEvidence::Keyword(fault)) => Some(Box::new(fault.clone())),
        _ => None,
    }
}

/// The record of dropping top-level `property` because `problem` refused its
/// value. Every drop is built here, so each keeps the validator's typed
/// operands for the member that failed beside the property the run discarded.
pub(super) fn dropped_optional(
    property: String,
    source: DroppedOptionalSource,
    stage: DroppedOptionalStage,
    problem: &ValidationProblem,
) -> DroppedOptional {
    use simplified_schema::{ValidationEvidence, ValidationProblemCode};
    DroppedOptional {
        property,
        source,
        stage,
        reason: drop_reason(problem),
        pointer: drop_pointer(problem),
        offending_properties: problem.offending_properties.clone(),
        suggestion: match &problem.evidence {
            Some(ValidationEvidence::NearMissKey { candidate }) => Some(candidate.clone()),
            _ => None,
        },
        // An unknown key's hint is the validator's own advice sentence; only
        // a removed key's is the schema author's text.
        replacement: (problem.code == ValidationProblemCode::RemovedKey).then(|| problem.hint.clone()).flatten(),
        code: problem.code,
        keyword: drop_keyword(problem),
        file_reference: problem.file_reference.clone(),
    }
}

/// `source_drops` less each property an override also supplied: the run
/// judged the override, so the document's displaced value is not reported as
/// the invalid one.
fn without_displaced(source_drops: Vec<DroppedOptional>, override_drops: &[DroppedOptional]) -> Vec<DroppedOptional> {
    source_drops
        .into_iter()
        .filter(|drop| !override_drops.iter().any(|supplied| supplied.property == drop.property))
        .collect()
}

/// Build a clone of `source` with each invalid-optional key removed from
/// the markdown's frontmatter. Returns the modified source plus a record
/// of every property that was actually elided.
pub(super) fn source_with_dropped_optionals(
    source: &ResolvedCompositionSource,
    invalid_optional: &[ValidationProblem],
) -> (ResolvedCompositionSource, Vec<DroppedOptional>) {
    let mut clone = source.clone();
    let map = clone.markdown.frontmatter_mut().as_map_mut();
    let mut drops = Vec::new();
    for problem in invalid_optional {
        let Some(name) = top_level_pointer_segment(&problem.path) else {
            continue;
        };
        if map.shift_remove(&name).is_some() {
            tracing::warn!(
                property = %name,
                pointer = %problem.path,
                message = %problem.message,
                "dropping optional schema property with invalid value",
            );
            drops.push(dropped_optional(name, DroppedOptionalSource::Frontmatter, DroppedOptionalStage::Composition, problem));
        }
    }
    (clone, drops)
}

/// Build a clone of `options` with each invalid-optional key removed from
/// the run's `set_overrides` JSON object. Returns the modified options
/// plus a record of every override that was elided.
///
/// CLI-supplied values (`key=value` setters and `--set` JSON) land in
/// `set_overrides` and are applied on top of frontmatter by Darkmatter's
/// compose stage. Dropping them on retry mirrors the source-level drop so
/// run-scoped invalid optionals follow the same rule as file-authored
/// invalid optionals: warn, elide, re-compose, re-validate.
pub(super) fn options_with_dropped_optionals(
    mut options: PrepareOptions,
    invalid_optional: &[ValidationProblem],
) -> (PrepareOptions, Vec<DroppedOptional>) {
    let mut drops = Vec::new();
    let Some(serde_json::Value::Object(ref mut map)) = options.set_overrides else {
        return (options, drops);
    };
    for problem in invalid_optional {
        let Some(name) = top_level_pointer_segment(&problem.path) else {
            continue;
        };
        if map.remove(&name).is_some() {
            tracing::warn!(
                property = %name,
                pointer = %problem.path,
                message = %problem.message,
                "dropping optional schema override with invalid value",
            );
            drops.push(dropped_optional(name, DroppedOptionalSource::Override, DroppedOptionalStage::Composition, problem));
        }
    }
    (options, drops)
}

pub(super) fn filter_droppable_invalid_optionals(
    invalid_optional: &[ValidationProblem],
    effective: Option<&EffectiveSchema>,
) -> Vec<ValidationProblem> {
    let shape: Option<&SchemaShape> = effective.and_then(|e| match e.simplified.as_ref() {
        Some(SchemaRoot::Single(s)) => Some(s),
        Some(SchemaRoot::Union(_)) | None => None,
    });
    invalid_optional
        .iter()
        .filter(|problem| {
            top_level_pointer_segment(&problem.path)
                .is_none_or(|name| !is_eager(shape, &name))
        })
        .cloned()
        .collect()
}

// -- categorization ---------------------------------------------------------
