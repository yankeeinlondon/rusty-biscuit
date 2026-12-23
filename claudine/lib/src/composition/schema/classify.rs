use super::*;

pub(super) struct CategorizedProblems {
    pub(super) missing_required: Vec<MissingProperty>,
    pub(super) invalid_required: Vec<ValidationProblem>,
    pub(super) invalid_optional: Vec<ValidationProblem>,
    pub(super) pointer_paths: Vec<String>,
}

pub(super) fn categorize_problems(
    problems: &[ValidationProblem],
    effective: Option<&EffectiveSchema>,
    phase: Option<SchemaPhase>,
) -> CategorizedProblems {
    let mut missing_required = Vec::new();
    let mut invalid_required = Vec::new();
    let mut invalid_optional = Vec::new();
    let mut pointer_paths = Vec::new();

    let shape: Option<&SchemaShape> = effective.and_then(|e| match e.simplified.as_ref() {
        Some(SchemaRoot::Single(s)) => Some(s),
        Some(SchemaRoot::Union(_)) | None => None,
    });

    for problem in problems {
        pointer_paths.push(problem.path.clone());
        match problem.kind {
            // Only a top-level property can be collected; a field missing
            // inside a value (`/content_policy/0` lacks `rule`) is a problem
            // of that value and keeps its instance path.
            ValidationProblemKind::Missing if problem.path.is_empty() => {
                let name = problem
                    .property
                    .clone()
                    .unwrap_or_else(|| problem.path.clone());
                let atom = shape.and_then(|s| atom_for_property(s, &name));
                let (type_label, description, interactive_shape) = match atom {
                    Some(a) => (
                        Some(type_label_for_atom(a)),
                        a.description.clone(),
                        interactive_shape_for_atom(a),
                    ),
                    None => (None, None, None),
                };
                missing_required.push(MissingProperty {
                    name,
                    type_label,
                    description,
                    interactive_shape,
                });
            }
            ValidationProblemKind::Missing
            | ValidationProblemKind::Type
            | ValidationProblemKind::Invalid => {
                let top = top_level_pointer_segment(&problem.path);
                // A Claudine control is hard at every phase: an invalid one
                // blocks the launch rather than being cleaned away.
                let hard_at_this_phase = top
                    .as_deref()
                    .map(|name| {
                        effective.is_some_and(|effective| super::bundle::is_claudine_owned(effective, name))
                            || is_required(shape, name)
                            || (phase == Some(SchemaPhase::Launch) && is_eager(shape, name))
                    })
                    .unwrap_or(true);
                if hard_at_this_phase {
                    invalid_required.push(problem.clone());
                } else {
                    invalid_optional.push(problem.clone());
                }
            }
        }
    }

    CategorizedProblems {
        missing_required,
        invalid_required,
        invalid_optional,
        pointer_paths,
    }
}

pub(super) fn atom_for_property<'s>(shape: &'s SchemaShape, name: &str) -> Option<&'s PropertyAtom> {
    let def = shape.properties.get(name)?;
    match def {
        PropertyDef::Single(atom) => Some(atom),
        // Property-level unions cannot be reduced to a single atom; the
        // type label is left blank so the renderer falls back to a
        // generic "(unknown type)" hint.
        PropertyDef::Union(_) => None,
    }
}

/// Whether any arm of `name` carries `eager` (on the value or, for an array
/// property, on the array itself). A present eager value is validated at
/// launch; `required` independently controls presence.
pub(super) fn is_eager(shape: Option<&SchemaShape>, name: &str) -> bool {
    let Some(def) = shape.and_then(|shape| shape.properties.get(name)) else {
        return false;
    };
    any_atom_constraint(def, |c| matches!(c, Constraint::Eager))
}

/// Whether any atom of `def` declares a constraint matching `predicate`, on
/// the value or the array. The alternatives of a resolved union-typed
/// reference (`U(required)`, `U[]`) count as arms, because Darkmatter hoists
/// their presence markers to the property.
pub(super) fn any_atom_constraint(def: &PropertyDef, predicate: impl Fn(&Constraint) -> bool + Copy) -> bool {
    fn atom_matches(atom: &PropertyAtom, predicate: impl Fn(&Constraint) -> bool + Copy) -> bool {
        atom.constraints
            .iter()
            .chain(atom.array_constraints.iter())
            .any(predicate)
            || atom
                .union_arms()
                .is_some_and(|arms| arms.iter().any(|arm| atom_matches(arm, predicate)))
    }
    match def {
        PropertyDef::Single(atom) => atom_matches(atom, predicate),
        PropertyDef::Union(atoms) => atoms.iter().any(|atom| atom_matches(atom, predicate)),
    }
}

/// The top-level properties `report` accepted through their default.
fn defaulted_properties(report: &ValidationReport) -> std::collections::BTreeSet<&str> {
    report
        .defaults
        .iter()
        .filter_map(|applied| match applied.path.segments() {
            [name] => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

/// Reclassify a required top-level property whose effective value is `null`
/// from "invalid" to "missing".
///
/// A container ([`SchemaUse::Container`]) can author
/// `foo: {{ spec ? parent_dir(spec) + '/bar.md' : null }}`; when the
/// expression resolves to `null` the caller must supply `foo` before it runs,
/// which is the interactive-collection path, not a wrong-type failure. A
/// prompt needs no promotion: its launch verdict treats such a `null` as a
/// placeholder, missing only for a `required; eager` property.
///
/// `instance` is the judged effective frontmatter when the caller has it;
/// the compose-time failure path has no instance and reads the validator's
/// typed [`NullValue`](simplified_schema::ValidationEvidence::NullValue)
/// evidence.
pub(super) fn promote_null_required_to_missing(
    categorized: &mut CategorizedProblems,
    effective: Option<&EffectiveSchema>,
    instance: Option<&serde_json::Value>,
) {
    let shape: Option<&SchemaShape> = effective.and_then(|e| match e.simplified.as_ref() {
        Some(SchemaRoot::Single(s)) => Some(s),
        Some(SchemaRoot::Union(_)) | None => None,
    });
    let Some(shape) = shape else {
        return;
    };
    let map = instance.and_then(serde_json::Value::as_object);
    let mut promoted: Vec<String> = Vec::new();
    categorized.invalid_required.retain(|problem| {
        let Some(name) = top_level_pointer_segment(&problem.path) else {
            return true;
        };
        let is_null = match map {
            Some(map) => map.get(&name).is_some_and(serde_json::Value::is_null),
            None => problem.evidence == Some(simplified_schema::ValidationEvidence::NullValue),
        };
        if !is_null || !is_required(Some(shape), &name) {
            return true;
        }
        if !promoted.contains(&name) {
            promoted.push(name);
        }
        false
    });
    for name in promoted {
        if categorized
            .missing_required
            .iter()
            .any(|missing| missing.name == name)
        {
            continue;
        }
        let atom = atom_for_property(shape, &name);
        let (type_label, description, interactive_shape) = match atom {
            Some(a) => (
                Some(type_label_for_atom(a)),
                a.description.clone(),
                interactive_shape_for_atom(a),
            ),
            None => (None, None, None),
        };
        categorized.missing_required.push(MissingProperty {
            name,
            type_label,
            description,
            interactive_shape,
        });
    }
}

pub(super) fn is_required(shape: Option<&SchemaShape>, name: &str) -> bool {
    let Some(shape) = shape else {
        // Without typed metadata we can't distinguish optional from required.
        // Be conservative: treat the property as required so unexpected
        // invalid values surface loudly instead of being silently dropped.
        return true;
    };
    let Some(def) = shape.properties.get(name) else {
        // Property not declared in the shape — extras are neither required
        // nor optional in our vocabulary. Treat as required for the same
        // reason.
        return true;
    };
    def.is_required()
}

/// Classify a validation problem set as a
/// [`CompositionError::UnresolvedFileReference`] when a **provided** value for
/// a `file`/`file[]` property with non-empty `match(...)` patterns failed
/// existence resolution (Darkmatter's `NoMatch` case).
///
/// This is the read-side twin of the missing-property classification: instead
/// of the value being *absent*, the user supplied a value best interpreted as a
/// **partial** — a substring to match against the property's `match(...)` glob
/// candidates. The CLI catches this variant and drives a confirmation dialog
/// (single match) or chooser (multiple), mirroring the missing-property loop.
///
/// A root union qualifies too: the `match` groups come from the arm a literal
/// discriminant settles, the arm that declares the property as
/// `file(match)`, or the D1 merge (one alternative per arm) when several do
/// (see [`supplied::file_reference_target`]).
///
/// Returns `None` when no problem qualifies, so the caller falls back to the
/// generic [`CompositionError::SchemaValidation`]. Only the first qualifying
/// property is surfaced; the interactive retry re-runs validation and picks up
/// any remaining ones one at a time.
pub(super) fn classify_unresolved_file_reference(
    source_path: &std::path::Path,
    problems: &[ValidationProblem],
    effective: Option<&EffectiveSchema>,
    instance: &serde_json::Value,
) -> Option<CompositionError> {
    let effective = effective?;
    for problem in problems {
        if !matches!(problem.file_reference, Some(simplified_schema::FileReferenceDiagnostic::NoMatch { .. })) {
            continue;
        }
        let Some(name) = top_level_pointer_segment(&problem.path) else {
            continue;
        };
        // A bare `file` (no glob) has nothing to walk — leave it to the generic
        // validation path.
        let Some(target) = supplied::file_reference_target(effective, &name, instance) else {
            continue;
        };
        let Some(provided) = provided_partial_value(instance.get(&name)) else {
            continue;
        };
        return Some(CompositionError::UnresolvedFileReference {
            source_path: source_path.to_path_buf(),
            property: name,
            provided,
            alternatives: target.alternatives,
            is_array: target.is_array,
            reason: problem.message.clone(),
            problem: Box::new(problem.clone()),
        });
    }
    None
}

/// Extract the user-provided partial from a frontmatter/override value.
///
/// Returns the string for a scalar `file` value (the substring to match against
/// the `match(...)` glob candidates). For a `file[]` value, accepts an array of
/// strings and uses the first non-empty string as the partial; a scalar string
/// is treated as single-element intent for convenience. Non-string array
/// elements or empty arrays are rejected and left to the generic
/// schema-validation path.
pub(super) fn provided_partial_value(value: Option<&serde_json::Value>) -> Option<String> {
    match value? {
        serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        serde_json::Value::Array(arr) => arr
            .iter()
            .find_map(|v| match v {
                serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
                _ => None,
            }),
        _ => None,
    }
}

/// Map a [`PropertyAtom`] to an [`InteractiveShape`] for CLI prompting.
///
/// Returns `None` when the atom describes a shape that cannot be
/// collected via a single TUI widget (e.g. `object`, `unknown`, or a semantic
/// definition artifact).
pub(super) fn interactive_shape_for_atom(atom: &PropertyAtom) -> Option<InteractiveShape> {
    match &atom.ty {
        TypeExpr::Primitive(SimplifiedType::Enum) => {
            let members: Vec<String> = atom
                .constraints
                .iter()
                .find_map(|c| match c {
                    Constraint::Members(m) => Some(m.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            if members.is_empty() {
                return None;
            }
            if atom.is_array {
                Some(InteractiveShape::EnumMany { members })
            } else {
                Some(InteractiveShape::EnumOne { members })
            }
        }
        TypeExpr::Primitive(SimplifiedType::Boolean | SimplifiedType::Boolish) => {
            Some(InteractiveShape::Boolean)
        }
        TypeExpr::Primitive(SimplifiedType::Number | SimplifiedType::NumberLike) => {
            let integer = atom
                .constraints
                .iter()
                .any(|c| matches!(c, Constraint::Integer));
            let (min, max) = min_max_constraints(atom);
            Some(InteractiveShape::Number { integer, min, max })
        }
        TypeExpr::Primitive(
            SimplifiedType::String
            | SimplifiedType::Yaml
            | SimplifiedType::Json
            | SimplifiedType::Expression
            | SimplifiedType::Alphanumeric
            | SimplifiedType::Shell,
        ) => {
            let (min_len, max_len) = string_length_constraints(atom);
            Some(InteractiveShape::Text {
                format: TextFormat::Plain,
                min_len,
                max_len,
            })
        }
        TypeExpr::Primitive(SimplifiedType::Date) => Some(InteractiveShape::Text {
            format: TextFormat::Date,
            min_len: None,
            max_len: None,
        }),
        TypeExpr::Primitive(SimplifiedType::DateTime) => Some(InteractiveShape::Text {
            format: TextFormat::DateTime,
            min_len: None,
            max_len: None,
        }),
        TypeExpr::Primitive(SimplifiedType::Time) => Some(InteractiveShape::Text {
            format: TextFormat::Time,
            min_len: None,
            max_len: None,
        }),
        TypeExpr::Primitive(SimplifiedType::Url) => Some(InteractiveShape::Text {
            format: TextFormat::Url,
            min_len: None,
            max_len: None,
        }),
        TypeExpr::Primitive(SimplifiedType::Email) => Some(InteractiveShape::Text {
            format: TextFormat::Email,
            min_len: None,
            max_len: None,
        }),
        TypeExpr::Primitive(SimplifiedType::File) => {
            let groups: Vec<Vec<String>> = atom
                .constraints
                .iter()
                .filter_map(|c| match c {
                    Constraint::Match(p) if !p.is_empty() => Some(p.clone()),
                    _ => None,
                })
                .collect();
            Some(InteractiveShape::File {
                is_array: atom.is_array,
                alternatives: if groups.is_empty() { Vec::new() } else { vec![groups] },
            })
        }
        // A `literal(...)` is a fixed `const` with exactly one valid value,
        // and `null` admits only null, so there is nothing to prompt for.
        TypeExpr::Primitive(
            SimplifiedType::Object
            | SimplifiedType::Unknown
            | SimplifiedType::Null
            | SimplifiedType::Literal
            | SimplifiedType::TypeDefinition
            | SimplifiedType::Schema,
        )
        | TypeExpr::InlineObject(_)
        | TypeExpr::Imported { .. }
        // A value with several alternatives has no single widget, as for a
        // property-level union.
        | TypeExpr::Union(_)
        | TypeExpr::Tuple(_)
        | TypeExpr::Function(_)
        // A recursive named type is a nested structure.
        | TypeExpr::Ref(_)
        // A pending template type has no widget until it resolves.
        | TypeExpr::Slot(_) => None,
    }
}

pub(super) fn min_max_constraints(atom: &PropertyAtom) -> (Option<f64>, Option<f64>) {
    let mut min: Option<f64> = None;
    let mut max: Option<f64> = None;
    for c in &atom.constraints {
        match c {
            Constraint::Min(v) => min = Some(*v),
            Constraint::Max(v) => max = Some(*v),
            _ => {}
        }
    }
    (min, max)
}

pub(super) fn string_length_constraints(atom: &PropertyAtom) -> (Option<usize>, Option<usize>) {
    let mut min_len: Option<usize> = None;
    let mut max_len: Option<usize> = None;
    for c in &atom.constraints {
        match c {
            Constraint::MinLen(v) => min_len = Some(*v),
            Constraint::MaxLen(v) => max_len = Some(*v),
            _ => {}
        }
    }
    (min_len, max_len)
}

pub(super) fn type_label_for_atom(atom: &PropertyAtom) -> String {
    let suffix = if atom.is_array { "[]" } else { "" };
    match &atom.ty {
        TypeExpr::Primitive(SimplifiedType::Enum) => {
            let members = atom.constraints.iter().find_map(|c| match c {
                Constraint::Members(m) => Some(m.join("|")),
                _ => None,
            });
            match members {
                Some(m) => format!("enum({m}){suffix}"),
                None => format!("enum(){suffix}"),
            }
        }
        TypeExpr::Primitive(ty) => format!("{base}{suffix}", base = ty.as_keyword()),
        TypeExpr::InlineObject(_) => format!("object{suffix}"),
        TypeExpr::Imported { name, reference } => format!("{name}{suffix}@{reference}"),
        TypeExpr::Union(_) => format!("union{suffix}"),
        TypeExpr::Tuple(_) => format!("tuple{suffix}"),
        TypeExpr::Function(_) => format!("function{suffix}"),
        TypeExpr::Ref(key) => format!("{name}{suffix}", name = key.name),
        // A template type is labeled as authored until it resolves.
        TypeExpr::Slot(slot) => format!("{{{{ {} }}}}{suffix}", slot.expression),
    }
}

// -- status report ----------------------------------------------------------

/// Structured per-property status of a schema-validated composition.
///
/// Used by the CLI to render the diagnostic status report (Phase 3 Task 1)
/// before driving interactive collection of missing required properties.
/// Tests should assert on the structured fields rather than rendered
/// terminal output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaStatusReport {
    /// The prompt file whose schema was evaluated.
    pub source_path: std::path::PathBuf,
    /// Required properties in declaration order.
    pub required: Vec<PropertyStatus>,
    /// Optional properties in declaration order.
    pub optional: Vec<PropertyStatus>,
    /// `true` when at least one optional property had an invalid value
    /// (these are dropped by the validation retry but worth surfacing).
    pub has_invalid_optional: bool,
    /// `true` when the schema is raw JSON Schema (no SimplifiedSchema
    /// metadata is available, so property listing falls back to the
    /// validator's pointer paths).
    pub raw_json_schema: bool,
}

/// Per-property status entry inside a [`SchemaStatusReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyStatus {
    /// Property name as declared in the schema.
    pub name: String,
    /// Schema type label (e.g. `string`, `enum(a|b|c)`, `number[]`).
    pub type_label: String,
    /// Schema-declared description for the property, if any.
    pub description: Option<String>,
    /// Validation outcome for the property under current frontmatter.
    pub state: PropertyState,
}

/// Validation outcome for a single property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyState {
    /// The property is present and validates against the schema.
    Valid,
    /// The property is present but violates a schema constraint.
    Invalid,
    /// The property is absent from the (effective) frontmatter.
    Missing,
    /// The property is required by completion but not at launch, and is
    /// absent (or holds the document's own `null` placeholder): a later actor
    /// (a lifecycle `set`, the inline agent, or the closure for
    /// `last_updated`) is expected to supply it. Only reported when the
    /// report was judged at [`SchemaPhase::Launch`], for an agent prompt.
    Deferred,
    /// The property is required, absent, and answered by its schema
    /// `default(...)`, which composition inserts; it is never collected.
    Defaulted,
}

/// Build a [`SchemaStatusReport`] for the agent prompt `source` under the
/// supplied `set_overrides`, mirroring the validation Darkmatter would run
/// during composition.
///
/// `file_ref_fallback_dir` is captured launch metadata retained by
/// `file`-typed property diagnostics. Pass `None` only when no launch area is
/// known (for example, in unit tests).
///
/// Returns `Ok(None)` when the document has no `$schema` declaration.
///
/// ## Errors
///
/// Returns [`CompositionError::SchemaLoad`] when the document's `$schema`
/// reference cannot be resolved or compiled.
pub fn build_schema_status_report(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    trigger_findings: &super::TriggerFindings,
) -> Result<Option<SchemaStatusReport>, CompositionError> {
    build_schema_status_report_for_mode(
        source,
        set_overrides,
        file_ref_fallback_dir,
        file_resolution_context,
        SchemaUse::Prompt,
        trigger_findings,
        None,
    )
}

/// [`build_schema_status_report`] judged for `schema_use`, by the same
/// verdict [`super::pre_validate_schema_for_mode`] reaches.
///
/// For a prompt a required-but-not-eager property that is absent is
/// reported as [`PropertyState::Deferred`] rather than [`PropertyState::Missing`].
/// A `$schema` template resolves through `slot_session`, as for
/// [`super::pre_validate_schema_for_mode`].
///
/// ## Errors
///
/// See [`build_schema_status_report`].
pub fn build_schema_status_report_for_mode(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    schema_use: SchemaUse,
    trigger_findings: &super::TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<Option<SchemaStatusReport>, CompositionError> {
    let phase = schema_use.phase();
    // Skip when the document has no `$schema`.
    if source
        .markdown
        .frontmatter()
        .as_map()
        .get("$schema")
        .is_none()
    {
        return Ok(None);
    }

    let callers = override_records(set_overrides, file_resolution_context, file_ref_fallback_dir);
    let snapshot = super::build_effective_instance(source, set_overrides);
    let effective = load_effective_schema(
        source,
        Some(&snapshot),
        file_ref_fallback_dir,
        file_resolution_context,
        &callers,
        trigger_findings,
        slot_session,
    )?;
    let Some(effective) = effective else {
        // Raw JSON Schema (no SimplifiedSchema projection): we can still
        // run validation, but without typed metadata for per-property
        // categorization. Return a minimal report flagged as raw.
        return Ok(Some(SchemaStatusReport {
            source_path: source.resolved_path.clone(),
            required: Vec::new(),
            optional: Vec::new(),
            has_invalid_optional: false,
            raw_json_schema: true,
        }));
    };

    // Build a frontmatter view with `set_overrides` applied so the
    // validation result reflects what the user has supplied on the
    // command line so far.
    let mut fm_map: serde_json::Map<String, serde_json::Value> = source
        .markdown
        .frontmatter()
        .as_map()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if let Some(serde_json::Value::Object(overrides)) = set_overrides {
        for (k, v) in overrides {
            fm_map.insert(k.clone(), v.clone());
        }
    }

    // Judged on the text composition reads, which Darkmatter decodes from
    // the stored tokens and never defers as a template; `fm_map` keeps them
    // so the status below still sees them as data rather than pending.
    let stored = serde_json::Value::Object(fm_map.clone());
    let positions = simplified_schema::PositionMap::new();
    let mut report = match schema_use {
        SchemaUse::Prompt => {
            let document_keys = super::document_authored_keys(source, &super::override_keys(set_overrides), None);
            effective.validate_prompt_launch(&stored, &document_keys, &positions).map(|launch| launch.report)
        }
        SchemaUse::Container => effective.validate_stored(&stored, &positions, phase),
    }
    .map_err(|error| {
        schema_error_to_composition_error(
            &source.resolved_path,
            error.to_string(),
            Some(&error),
        )
    })?;
    let caller_resolved =
        caller_resolved_file_properties(
            &report.problems,
            set_overrides,
            file_ref_fallback_dir,
            file_resolution_context,
        );
    report.problems.retain(|problem| {
        matches!(problem.kind, ValidationProblemKind::Missing)
            || !(caller_resolved.contains(&problem.path)
                || top_level_pointer_segment(&problem.path)
                    .is_some_and(|name| caller_resolved.contains(&name)))
    });
    Ok(status_report_from_validation(
        &effective,
        phase,
        &source.resolved_path,
        fm_map,
        &report,
    ))
}

/// Build a status report from the validation pass that judged the same
/// effective schema and instance.
pub(in crate::composition) fn status_report_from_validation(
    effective: &EffectiveSchema,
    phase: Option<SchemaPhase>,
    source_path: &std::path::Path,
    fm_map: serde_json::Map<String, serde_json::Value>,
    report: &ValidationReport,
) -> Option<SchemaStatusReport> {

    // Walk problems and build a per-property index keyed by top-level
    // segment / property name.
    //
    // Composition-tolerant: Type/Invalid verdicts against a raw value that
    // contains Darkmatter template syntax (`{{ ... }}`) are deferred — the
    // status report mirrors what the preflight + prepare pipeline will
    // ultimately see, which is the *effective* frontmatter after
    // composition. Flagging `runtime_agent: '{{ env.AGENT }}'` as Invalid
    // here would contradict the (correct) successful execution that
    // follows. See `features/2026-05-15-schemas/review-4.md`.
    let mut missing_by_name: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    let mut invalid_by_name: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    for problem in &report.problems {
        match problem.kind {
            // A field missing inside a value makes that value invalid.
            ValidationProblemKind::Missing if problem.path.is_empty() => {
                let name = problem
                    .property
                    .clone()
                    .unwrap_or_else(|| problem.path.clone());
                missing_by_name.insert(name);
            }
            ValidationProblemKind::Missing
            | ValidationProblemKind::Type
            | ValidationProblemKind::Invalid => {
                let Some(name) = top_level_pointer_segment(&problem.path) else {
                    continue;
                };
                if value_needs_composition(fm_map.get(&name)) {
                    continue;
                }
                invalid_by_name.insert(name);
            }
        }
    }

    let defaulted = defaulted_properties(report);

    let shape = match effective.simplified.as_ref() {
        Some(SchemaRoot::Single(s)) => s,
        // Root-level unions don't expose a single property table; report
        // as raw so the CLI falls back to a minimal listing.
        _ => {
            return Some(SchemaStatusReport {
                source_path: source_path.to_path_buf(),
                required: Vec::new(),
                optional: Vec::new(),
                has_invalid_optional: false,
                raw_json_schema: true,
            });
        }
    };

    let mut required = Vec::new();
    let mut optional = Vec::new();
    let mut has_invalid_optional = false;

    for (name, def) in &shape.properties {
        let is_present = fm_map.contains_key(name);
        let is_null = fm_map.get(name).is_some_and(serde_json::Value::is_null);
        let is_missing = missing_by_name.contains(name);
        let is_invalid = invalid_by_name.contains(name);
        // A prompt's launch verdict owes nothing for a required property it
        // did not report missing: its value is due at completion, so its
        // absence (or the document's `null` placeholder) is deferred.
        let deferred = phase == Some(SchemaPhase::Launch)
            && is_required(Some(shape), name)
            && !is_missing
            && (!is_present || is_null);
        let state = if is_invalid {
            PropertyState::Invalid
        } else if (!is_present || is_null) && defaulted.contains(name.as_str()) {
            PropertyState::Defaulted
        } else if deferred {
            PropertyState::Deferred
        } else if is_missing || !is_present {
            PropertyState::Missing
        } else {
            PropertyState::Valid
        };

        let (type_label, description) = match def {
            PropertyDef::Single(atom) => (type_label_for_atom(atom), atom.description.clone()),
            PropertyDef::Union(_) => (
                "<union>".to_string(),
                None,
            ),
        };

        let entry = PropertyStatus {
            name: name.clone(),
            type_label,
            description,
            state,
        };

        if is_required(Some(shape), name) {
            required.push(entry);
        } else {
            if state == PropertyState::Invalid {
                has_invalid_optional = true;
            }
            optional.push(entry);
        }
    }

    Some(SchemaStatusReport {
        source_path: source_path.to_path_buf(),
        required,
        optional,
        has_invalid_optional,
        raw_json_schema: false,
    })
}

#[cfg(test)]
mod semantic_type_tests {
    use super::*;

    #[test]
    fn semantic_schema_types_are_not_single_widget_values() {
        for ty in [SimplifiedType::TypeDefinition, SimplifiedType::Schema] {
            let scalar = PropertyAtom::bare(ty);
            let mut array = PropertyAtom::bare(ty);
            array.is_array = true;

            assert_eq!(interactive_shape_for_atom(&scalar), None);
            assert_eq!(interactive_shape_for_atom(&array), None);
        }
    }
}
