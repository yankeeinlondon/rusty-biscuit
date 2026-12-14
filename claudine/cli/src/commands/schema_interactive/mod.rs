//! Interactive collection of schema-required properties (Phase 3).
//!
//! `CompositionError` is a large enum (several variants carry `PathBuf`
//! plus structured detail), and clippy flags `Result<_, CompositionError>`
//! returns as a "large `Err`" anti-pattern. The signatures in this
//! module match the existing CLI composition helpers (see
//! `commands/compose.rs`), so boxing the error here would force every
//! caller to unbox. Mirror the `compose.rs` allow-attribute instead.
#![allow(clippy::result_large_err)]
//!
//! When [`claudine::composition::prepare_direct_with_schema`] (or the
//! inline variant) returns [`CompositionError::MissingProperties`] and
//! [`InteractiveSchemaOptions::allowed`] resolves to `true`, the CLI
//! invokes [`collect_missing_values`] to drive a `biscuit-tui` prompt for
//! each missing property and produces a JSON override map that the
//! caller merges into the existing `--set` / shorthand overrides before
//! retrying preparation.
//!
//! The status report is rendered separately via [`render_status_report`]
//! (see the [`status`] submodule). Tests should assert on the structured
//! [`SchemaStatusReport`](claudine::composition::SchemaStatusReport) returned
//! by the library rather than the rendered terminal output.

use std::io;
use std::path::Path;

use biscuit_file::{FileReference, to_forward_slash_string};
use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::terminal::Terminal;
use claudine::composition::{
    CompositionError, DroppedOptional, FileDetail, InteractiveSchemaOptions,
    InteractiveShape, MissingProperty, PreValidatedSchema, ResolvedCompositionSource, SchemaUse, TextFormat,
    build_schema_status_report_for_mode, extract_markdown_detail, pre_validate_schema_for_mode,
};
use biscuit_tui::prelude::*;

use crate::completion::autocomplete_ui::{choose_many_files, choose_one_file, confirm_one_file};
use crate::completion::schema_completion::file_candidate_paths;
use crate::completion::scopes::{self, ScopeContext};

mod status;
mod supplied;

pub use status::render_status_report;
pub(crate) use supplied::{resolve_supplied_file_inputs, supplied_file_candidates};
use status::escape_prose;

/// Resolve [`InteractiveSchemaOptions`] from the user config plus
/// current stdin/stderr TTY state and the `--silent` flag.
///
/// `prompt_for_missing` reads the user-scoped config (silently defaults
/// to `true` when the config cannot be loaded). The TTY flags are
/// detected against `std::io::stdin()` and `std::io::stderr()`.
pub fn resolve_interactive_options(silent: bool) -> InteractiveSchemaOptions {
    use std::io::IsTerminal;

    let prompt_for_missing = claudine::dispatch::loader::load_claudine_config(None, None)
        .ok()
        .map(|c| c.prompt_for_missing)
        .unwrap_or(true);

    InteractiveSchemaOptions {
        prompt_for_missing,
        stdin_is_tty: std::io::stdin().is_terminal(),
        stderr_is_tty: std::io::stderr().is_terminal(),
        silent,
    }
}

/// Pre-prepare schema validation with interactive collection of missing
/// required values when allowed.
///
/// Wraps [`pre_validate_schema_for_mode`]. On `MissingProperties` and when
/// `interactive.allowed()` is `true`:
///
/// 1. Properties with no [`InteractiveShape`] short-circuit to
///    [`CompositionError::UnsupportedInteractiveSchema`] — matching the
///    direct `compose` path.
/// 2. The schema status report is rendered to `term`, judged for
///    `schema_use` (a prompt defers required-but-not-eager gaps).
/// 3. [`collect_missing_values`] drives a `biscuit-tui` prompt per
///    missing property.
/// 4. Collected values are merged into `set_overrides` and validation
///    is re-run.
///
/// Use BEFORE the pre-flight phase so all schema-related errors surface
/// as typed [`CompositionError`] rather than Darkmatter's raw
/// `MarkdownError::SchemaValidationFailed`. A `$schema` template resolves
/// through `slot_session`, the session the composition then takes.
///
/// ## Errors
///
/// Returns the typed `CompositionError` from [`pre_validate_schema_for_mode`] when
/// validation cannot be satisfied (including after interactive
/// collection). User cancellation of the prompt bubbles back as the
/// original `MissingProperties` error so the CLI shows the non-TTY
/// remediation block.
#[allow(clippy::too_many_arguments)]
pub fn pre_validate_with_interactive_collection(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    interactive: InteractiveSchemaOptions,
    term: &Terminal,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    defer_schema_verdict: bool,
    schema_use: SchemaUse,
    trigger_findings: &claudine::composition::TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<PreValidatedSchema, CompositionError> {
    let first = pre_validate_schema_for_mode(
        source,
        set_overrides,
        file_ref_fallback_dir,
        file_resolution_context,
        schema_use,
        trigger_findings,
        slot_session,
    );
    let Err(err) = first else {
        return first;
    };

    // Caller records need canonical projection before a file-schema verdict:
    // this pre-validator has only raw setters and cannot preserve their
    // authoring context in a failure. The caller may therefore defer a plain
    // schema verdict to preparation. Only that verdict defers: missing-value
    // collection below still runs here, as does the partial-file fallback for
    // the shapes `resolve_supplied_file_inputs` left unresolved.
    if defer_schema_verdict && matches!(err, CompositionError::SchemaValidation { .. }) {
        return Ok(PreValidatedSchema {
            source: source.clone(),
            set_overrides: set_overrides.cloned(),
            dropped_optionals: Vec::new(),
        });
    }

    // A provided `file(match)` partial that failed literal resolution is
    // resolved via a glob+substring confirmation dialog / chooser, symmetric to
    // the missing-property flow below.
    if matches!(err, CompositionError::UnresolvedFileReference { .. }) {
        return resolve_unresolved_file_reference(
            source,
            set_overrides,
            interactive,
            err,
            file_ref_fallback_dir,
            file_resolution_context,
            schema_use,
            trigger_findings,
            slot_session,
        );
    }

    let CompositionError::MissingProperties {
        ref missing,
        ref source_path,
        ..
    } = err
    else {
        return Err(err);
    };

    if !interactive.allowed() {
        return Err(err);
    }

    if let Some(prop) = missing.iter().find(|p| p.interactive_shape.is_none()) {
        return Err(CompositionError::UnsupportedInteractiveSchema {
            source_path: source_path.clone(),
            property: prop.name.clone(),
            shape: prop
                .type_label
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
        });
    }

    if let Ok(Some(report)) = build_schema_status_report_for_mode(
        source,
        set_overrides,
        file_ref_fallback_dir,
        file_resolution_context,
        schema_use,
        trigger_findings,
        slot_session,
    ) {
        render_status_report(&report, term);
    }

    let collected = match collect_missing_values(missing) {
        Ok(map) => map,
        Err(_) => return Err(err),
    };
    if collected.is_empty() {
        return Err(err);
    }

    let merged = merge_overrides(set_overrides, collected);
    pre_validate_schema_for_mode(
        source,
        Some(&serde_json::Value::Object(merged)),
        file_ref_fallback_dir,
        file_resolution_context,
        schema_use,
        trigger_findings,
        slot_session,
    )
}

/// Resolve a [`CompositionError::UnresolvedFileReference`] by treating the
/// provided value as a partial: walk the property's `match(...)` glob from the
/// launch area, filter by the provided substring, and drive a confirmation
/// dialog (single match) or chooser (multiple). On selection, rewrite the
/// property override and re-run [`pre_validate_schema_for_mode`] once.
///
/// This is the residual path: a caller-supplied partial is normally completed
/// earlier by `resolve_supplied_file_inputs`, which reaches only shapes whose
/// file metadata is unambiguous. Root-level unions with zero or several
/// applicable arms, and unions with referenced arms, still arrive here.
///
/// The original error is preserved unchanged when the session is not
/// interactive, when zero candidates match the partial, or when the user
/// declines / cancels — so the caller renders the actionable "no existing file
/// matched reference" text just as before.
#[allow(clippy::too_many_arguments)]
fn resolve_unresolved_file_reference(
    source: &ResolvedCompositionSource,
    set_overrides: Option<&serde_json::Value>,
    interactive: InteractiveSchemaOptions,
    err: CompositionError,
    file_ref_fallback_dir: Option<&std::path::Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    schema_use: SchemaUse,
    trigger_findings: &claudine::composition::TriggerFindings,
    slot_session: Option<&std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<PreValidatedSchema, CompositionError> {
    let CompositionError::UnresolvedFileReference {
        ref property,
        ref provided,
        ref alternatives,
        is_array,
        ..
    } = err
    else {
        return Err(err);
    };

    // Non-interactive → keep the pre-existing schema-validation surface so
    // scripts / CI output stay byte-identical to before this feature.
    if !interactive.allowed() {
        return Err(downgrade_to_schema_validation(err));
    }

    let resolved = match resolve_provided_file_reference(property, provided, alternatives, is_array) {
        Ok(Some(value)) => value,
        // Zero glob+substring matches, the user declined / cancelled, or the
        // chooser failed → fall back to the original schema-validation error,
        // preserving the actionable "no existing file matched reference" text.
        Ok(None) | Err(_) => return Err(downgrade_to_schema_validation(err)),
    };

    let mut collected = serde_json::Map::new();
    collected.insert(property.clone(), resolved);
    let merged = merge_overrides(set_overrides, collected);
    pre_validate_schema_for_mode(
        source,
        Some(&serde_json::Value::Object(merged)),
        file_ref_fallback_dir,
        file_resolution_context,
        schema_use,
        trigger_findings,
        slot_session,
    )
}

/// Convert an [`CompositionError::UnresolvedFileReference`] back to the
/// equivalent [`CompositionError::SchemaValidation`] it was classified from.
///
/// `UnresolvedFileReference` is an internal signal that lets the CLI offer an
/// interactive glob+substring resolution. When that resolution is unavailable
/// (non-interactive) or unsuccessful (zero matches / declined), the user must
/// see exactly the schema-validation surface they saw before this feature — the
/// conversion retains the validator's original problem as well as the native
/// summary and pointer (`"/{property}: {reason}"`).
fn downgrade_to_schema_validation(err: CompositionError) -> CompositionError {
    match err {
        CompositionError::UnresolvedFileReference {
            source_path,
            property,
            reason,
            problem,
            ..
        } => {
            let pointer = format!("/{property}");
            CompositionError::SchemaValidation {
                source_path,
                message: format!("{pointer}: {reason}"),
                problems: vec![pointer],
                violations: vec![*problem],
                // Only a reference no file matched becomes an unresolved
                // partial.
                failures: vec![biscuit_file::ResolutionFailure::NoMatch],
            }
        }
        other => other,
    }
}

/// Walk a `file(match)` property's glob candidates, filter by the provided
/// partial, and drive the confirmation dialog / chooser.
///
/// Returns `Ok(None)` on zero matches or user cancellation/decline. The
/// resolved value is an absolute path string, array-wrapped for `file[]`.
fn resolve_provided_file_reference(
    property: &str,
    provided: &str,
    alternatives: &[Vec<Vec<String>>],
    is_array: bool,
) -> io::Result<Option<serde_json::Value>> {
    let ctx = ScopeContext::discover();
    let Some(path) = choose_provided_file_reference(property, provided, alternatives, &ctx)? else {
        return Ok(None);
    };
    let value = resolve_file_value(&path, &ctx)?;
    if is_array {
        Ok(Some(serde_json::Value::Array(vec![value])))
    } else {
        Ok(Some(value))
    }
}

fn choose_provided_file_reference(
    property: &str,
    provided: &str,
    alternatives: &[Vec<Vec<String>>],
    ctx: &ScopeContext,
) -> io::Result<Option<std::path::PathBuf>> {
    let candidates = provided_partial_candidates(alternatives, provided, ctx);
    if candidates.is_empty() {
        return Ok(None);
    }

    let options: Vec<ChoiceOption<FileDetail>> = candidates
        .iter()
        .map(|path| {
            let detail = extract_file_detail(path);
            // As in `collect_file`: `match(...)` candidates routinely share a
            // basename, so the visible label is the cwd/repo-relative path.
            let label = path_label(path, ctx);
            ChoiceOption::new(label.clone(), label, detail)
        })
        .collect();

    let term = crate::log::terminal();
    let intro = format!(
        "The value provided for {property} did not match a file directly; \
         resolving `{provided}` against the closest candidate:",
    );
    eprintln!("{}", Prose::new(intro).render(&term));

    let selected = match options.len() {
        1 => {
            let detail = &options[0].value;
            if confirm_one_file(detail)? {
                Some(detail.clone())
            } else {
                None
            }
        }
        _ => choose_one_file(options)?,
    };

    Ok(selected.map(|detail| detail.path))
}

/// Glob candidates filtered by the provided partial substring.
///
/// The testable core of [`resolve_provided_file_reference`]: the
/// `match(...)` candidates ([`file_candidate_paths`], in native order) whose
/// path contains `provided` (case-insensitive).
fn provided_partial_candidates(
    alternatives: &[Vec<Vec<String>>],
    provided: &str,
    ctx: &ScopeContext,
) -> Vec<std::path::PathBuf> {
    let mut candidates = file_candidate_paths(alternatives, ctx);
    let needle = provided.to_ascii_lowercase();
    candidates.retain(|path| scopes::path_matches_query(path, &needle));
    candidates
}

fn merge_overrides(
    base: Option<&serde_json::Value>,
    collected: serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    let mut out = match base {
        Some(serde_json::Value::Object(map)) => map.clone(),
        _ => serde_json::Map::new(),
    };
    for (k, v) in collected {
        out.insert(k, v);
    }
    out
}

/// Emit a user-visible stderr warning entry per dropped optional property
/// of `document`.
///
/// Schema validation silently elides optional application properties whose
/// value fails validation so the run can continue (an invalid Claudine
/// control fails the launch instead); without a CLI-level warning
/// users never learn that their supplied value was removed. This
/// surfaces each drop as the `composition.optional_dropped` entry a dry run
/// reports for it (always on, even under `--silent`), located at the
/// property the document wrote, every line of it marked, read from the text
/// the run already loaded.
///
/// `authored` is the document as the run loaded it, when its text is still
/// the text the value was judged in; without it, a drop names the file
/// alone.
pub fn emit_dropped_optional_warnings(
    drops: &[DroppedOptional],
    document: &std::path::Path,
    authored: Option<&claudine::composition::ResolvedCompositionSource>,
) {
    use claudine::composition::report_diagnostics::{authored_value_sites, dropped_optional_diagnostic};
    if drops.is_empty() {
        return;
    }
    let sites = authored.map(|source| authored_value_sites(source, drops.iter()
        .filter(|drop| drop.source == claudine::composition::DroppedOptionalSource::Frontmatter)
        .map(|drop| drop.property.as_str()))).unwrap_or_default();
    let records: Vec<_> = drops
        .iter()
        .map(|drop| {
            let site = sites.get(&drop.property).cloned();
            dropped_optional_diagnostic(document, drop, site)
        })
        .collect();
    crate::output::error_walker::emit_document_entries(&records);
}

/// Drive `biscuit-tui` prompts for each missing required property and
/// return the collected values as a JSON object.
///
/// ## Errors
///
/// Returns an `io::Error` when the user cancels the prompt (Ctrl-C or
/// Esc) or when a property has no [`InteractiveShape`] mapping (raw
/// JSON Schema, `object`, `any`, property-level union). The caller is
/// expected to surface these as a typed
/// [`CompositionError::UnsupportedInteractiveSchema`][unsupported] or
/// fall through to the non-interactive `MissingProperties` report.
///
/// [unsupported]: claudine::composition::CompositionError::UnsupportedInteractiveSchema
pub fn collect_missing_values(
    missing: &[MissingProperty],
) -> io::Result<serde_json::Map<String, serde_json::Value>> {
    let mut out = serde_json::Map::new();
    for prop in missing {
        let Some(shape) = prop.interactive_shape.as_ref() else {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "property `{name}` cannot be collected interactively",
                    name = prop.name
                ),
            ));
        };
        let value = prompt_for_property(prop, shape)?;
        out.insert(prop.name.clone(), value);
    }
    Ok(out)
}

fn prompt_for_property(
    prop: &MissingProperty,
    shape: &InteractiveShape,
) -> io::Result<serde_json::Value> {
    let term = crate::log::terminal();

    match shape {
        InteractiveShape::Boolean => {
            render_intro(prop, "boolean", &term);
            let label = Label::new(prop.name.clone(), LabelPosition::Above);
            let state = BooleanSwitchState::new().with_label(label);
            let value: bool = run_standalone(BooleanSwitch::new(), state, inline_height(2))?;
            Ok(serde_json::Value::Bool(value))
        }
        InteractiveShape::EnumOne { members } => {
            render_intro(prop, "enum", &term);
            let label = Label::new(prop.name.clone(), LabelPosition::Above);
            let options: Vec<ChoiceOption<String>> = members
                .iter()
                .map(|m| ChoiceOption::new(m.as_str(), m.as_str(), m.clone()))
                .collect();
            let height = chooser_height(options.len(), true);
            let state = ChooseOneState::from_options(options).with_label(label);
            let selected: Option<String> = run_standalone(ChooseOne::new(), state, height)?;
            match selected {
                Some(s) => Ok(serde_json::Value::String(s)),
                None => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "no value selected",
                )),
            }
        }
        InteractiveShape::EnumMany { members } => {
            render_intro(prop, "enum", &term);
            let label = Label::new(prop.name.clone(), LabelPosition::Above);
            let options: Vec<ChoiceOption<String>> = members
                .iter()
                .map(|m| ChoiceOption::new(m.as_str(), m.as_str(), m.clone()))
                .collect();
            let height = chooser_height(options.len(), true);
            let state = ChooseManyState::from_options(options).with_label(label);
            let selected: Vec<String> = run_standalone(ChooseMany::new(), state, height)?;
            Ok(serde_json::Value::Array(
                selected.into_iter().map(serde_json::Value::String).collect(),
            ))
        }
        InteractiveShape::Number { integer, min, max } => {
            render_intro(prop, "number", &term);
            collect_number(prop, *integer, *min, *max)
        }
        InteractiveShape::Text { format, min_len, max_len } => {
            render_intro(prop, "string", &term);
            collect_text(prop, *format, *min_len, *max_len)
        }
        InteractiveShape::File { is_array, alternatives } => {
            collect_file(prop, *is_array, alternatives)
        }
    }
}

fn render_intro(prop: &MissingProperty, kind: &str, term: &Terminal) {
    let message = match kind {
        "string" => format!(
            "The {} requires a string value; please input a value to continue:",
            prop.name
        ),
        "number" => format!(
            "The {} requires a numeric value; please input a value to continue:",
            prop.name
        ),
        "boolean" => format!("The {} requires a boolean value:", prop.name),
        _ => format!("Please provide a value for {}:", prop.name),
    };
    let mut prose = Prose::new(message);
    if let Some(desc) = prop.description.as_deref().filter(|d| !d.trim().is_empty()) {
        prose = Prose::new(format!("{}\n\n<i><dim>{}</dim></i>", prose.content(), escape_prose(desc)));
    }
    eprintln!("{}", prose.render(term));
}

fn collect_text(
    prop: &MissingProperty,
    _format: TextFormat,
    min_len: Option<usize>,
    max_len: Option<usize>,
) -> io::Result<serde_json::Value> {
    let label = Label::new(prop.name.clone(), LabelPosition::Above);
    let mut state = TextInputState::new().with_label(label);
    if let Some(max) = max_len {
        state = state.with_max_length(max);
    }
    let value: String = run_standalone(TextInput::new(), state, inline_height(2))?;
    if let Some(min) = min_len
        && value.chars().count() < min
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("value must be at least {min} characters"),
        ));
    }
    Ok(serde_json::Value::String(value))
}

/// Run a text input, parsing into a JSON number. On parse failure
/// re-prompt with an inline validation error and keep the previous
/// buffer contents so the user can correct the value.
fn collect_number(
    prop: &MissingProperty,
    integer: bool,
    min: Option<f64>,
    max: Option<f64>,
) -> io::Result<serde_json::Value> {
    let label = Label::new(prop.name.clone(), LabelPosition::Above);
    let mut previous: Option<(String, String)> = None;
    loop {
        let mut state = TextInputState::new().with_label(label.clone());
        if let Some((buf, err)) = previous.take() {
            state = state.with_value(&buf);
            state.set_validation_error(err);
        }
        // Three content rows (label, input, validation error): the widget
        // draws the error only when a row exists below the input.
        let raw: String = run_standalone(TextInput::new(), state, inline_height(3))?;
        match parse_number(&raw, integer, min, max) {
            Ok(value) => return Ok(value),
            Err(message) => {
                previous = Some((raw, message));
            }
        }
    }
}

fn parse_number(
    raw: &str,
    integer: bool,
    min: Option<f64>,
    max: Option<f64>,
) -> Result<serde_json::Value, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("value required".to_string());
    }
    let value = if integer {
        if let Ok(n) = trimmed.parse::<i64>() {
            serde_json::Value::Number(serde_json::Number::from(n))
        } else if let Ok(n) = trimmed.parse::<f64>()
            && n.fract() == 0.0
            && n.is_finite()
            && let Some(num) = serde_json::Number::from_f64(n)
        {
            serde_json::Value::Number(num)
        } else {
            return Err(format!("`{trimmed}` is not a valid integer"));
        }
    } else {
        if let Ok(n) = trimmed.parse::<i64>() {
            serde_json::Value::Number(serde_json::Number::from(n))
        } else if let Ok(n) = trimmed.parse::<f64>()
            && let Some(num) = serde_json::Number::from_f64(n)
        {
            serde_json::Value::Number(num)
        } else {
            return Err(format!("`{trimmed}` is not a valid number"));
        }
    };

    let float_value = value.as_f64().unwrap_or(f64::NAN);
    if let Some(lo) = min
        && float_value < lo
    {
        return Err(format!("value must be at least {lo}"));
    }
    if let Some(hi) = max
        && float_value > hi
    {
        return Err(format!("value must be at most {hi}"));
    }
    Ok(value)
}

/// Rows `run_standalone`'s default chrome adds around the widget: one row of
/// top padding and one of bottom padding, and the help hint is overlaid on
/// that bottom row. A viewport sized to the widget's content alone leaves the
/// widget no rows to draw in, or lets the hint cover its last one.
const STANDALONE_CHROME_ROWS: u16 = 2;

/// Inline viewport height for a widget that draws `content_rows` rows.
fn inline_height(content_rows: u16) -> Option<HeightSpec> {
    Some(HeightSpec::Cells(content_rows.saturating_add(STANDALONE_CHROME_ROWS)))
}

/// Cap on a chooser's inline viewport; a longer option list scrolls.
const CHOOSER_MAX_ROWS: u16 = 8;

/// Inline viewport height for a `ChooseOne`/`ChooseMany` prompt with
/// `option_count` options, plus the `LabelPosition::Above` row when
/// `labeled`, capped at [`CHOOSER_MAX_ROWS`]. Always `Some`, so the prompt
/// never enters the alternate screen.
///
/// The choosers' other conditional rows cannot appear for these callers:
/// the fuzzy-filter search line needs `with_filter_enabled(true)` and the
/// validation-error line needs a `required` or `min_selections` input, and
/// the `from_options` states set neither.
pub(crate) fn chooser_height(option_count: usize, labeled: bool) -> Option<HeightSpec> {
    let content = option_count.saturating_add(usize::from(labeled));
    let cap = usize::from(CHOOSER_MAX_ROWS - STANDALONE_CHROME_ROWS);
    // `content.min(cap) <= cap`, which fits in a `u16`.
    inline_height(content.min(cap) as u16)
}

fn collect_file(
    prop: &MissingProperty,
    is_array: bool,
    alternatives: &[Vec<Vec<String>>],
) -> io::Result<serde_json::Value> {
    let ctx = ScopeContext::discover();
    let paths = file_candidate_paths(alternatives, &ctx);

    if paths.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("no files available for `{}`", prop.name),
        ));
    }

    let options: Vec<ChoiceOption<FileDetail>> = paths
        .into_iter()
        .map(|path| {
            let detail = extract_file_detail(&path);
            // Display the repo/cwd-relative path (with extension), not
            // `detail.name`: `match(...)` candidates routinely share a basename
            // (every `**/*spec*.md` hit is `spec`), so the bare name leaves the
            // choices indistinguishable. The path is both the option id and the
            // visible label; the detail pane carries the rest.
            let label = path_label(&path, &ctx);
            ChoiceOption::new(label.clone(), label, detail)
        })
        .collect();

    let term = crate::log::terminal();
    let intro = format!(
        "The {} requires a valid file reference; choose from the files below:",
        prop.name
    );
    eprintln!("{}", Prose::new(intro).render(&term));
    if let Some(desc) = prop.description.as_deref().filter(|d| !d.trim().is_empty()) {
        eprintln!(
            "{}",
            Prose::new(format!("<i><dim>{}</dim></i>", escape_prose(desc))).render(&term)
        );
    }

    let selected = if is_array {
        let selected = choose_many_files(options)?;
        if selected.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "no files selected",
            ));
        }
        selected
            .into_iter()
            .map(|d| resolve_file_value(&d.path, &ctx))
            .collect::<io::Result<Vec<_>>>()?
    } else {
        let selected = choose_one_file(options)?.ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "no file selected")
        })?;
        vec![resolve_file_value(&selected.path, &ctx)?]
    };

    if is_array {
        Ok(serde_json::Value::Array(selected))
    } else {
        Ok(selected.into_iter().next().unwrap_or(serde_json::Value::Null))
    }
}

fn extract_file_detail(path: &Path) -> FileDetail {
    if let Some(ext) = path.extension().and_then(|e| e.to_str())
        && matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown")
    {
        return extract_markdown_detail(path, "FILE");
    }
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| to_forward_slash_string(path));
    FileDetail {
        badge: "FILE".to_string(),
        name,
        path: path.to_path_buf(),
        description: None,
        schema_lines: Vec::new(),
        has_custom_name: false,
    }
}

fn path_label(path: &Path, ctx: &ScopeContext) -> String {
    if let Some(root) = crate::completion::scopes::effective_repo_root(ctx)
        && let Ok(rel) = path.strip_prefix(root)
        && !rel.as_os_str().is_empty()
    {
        return to_forward_slash_string(rel);
    }
    if let Some(home) = &ctx.home
        && path.starts_with(home)
        && let Ok(rel) = path.strip_prefix(home)
        && !rel.as_os_str().is_empty()
    {
        return format!("~/{}", to_forward_slash_string(rel));
    }
    to_forward_slash_string(path)
}

/// The chosen candidate as a resolved absolute path, resolved through the
/// completion directory's context so it means what the run will read.
fn resolve_file_value(path: &Path, ctx: &ScopeContext) -> io::Result<serde_json::Value> {
    let context = crate::completion::scopes::file_resolution_context(ctx)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let reference = FileReference::new(path.to_str().unwrap_or(""))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let resolved = reference
        .resolve_in_context(&context)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("file not found: {}", to_forward_slash_string(path)),
            )
        })?;
    Ok(serde_json::Value::String(resolved.display().to_string()))
}

#[allow(dead_code)]
fn format_label(prop: &MissingProperty) -> String {
    let type_part = prop
        .type_label
        .as_deref()
        .filter(|t| !t.is_empty())
        .map(|t| format!(" ({t})"))
        .unwrap_or_default();
    let mut out = format!("{name}{type_part}", name = prop.name);
    if let Some(desc) = prop.description.as_deref().filter(|d| !d.trim().is_empty()) {
        out.push_str(" — ");
        out.push_str(desc);
    }
    out
}

#[cfg(test)]
mod tests;
