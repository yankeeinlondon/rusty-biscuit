//! Schema-trigger envelope parsing.
//!
//! A schema trigger is a standalone YAML file claiming the
//! `kind: schema-trigger` envelope — the same envelope-claiming pattern as
//! `kind: schema`. The envelope carries:
//!
//! - `match:` (required) — the match-expression payload parsed by
//!   [`super::grammar`].
//! - `$schema:` (optional) — the payload reference layered onto matching
//!   documents. This module records the raw authored value without
//!   resolving it; a trigger without one, or with `$schema: null`, is
//!   matcher-only and layers nothing. An empty carrier (`{}`, `[]`, blank
//!   text) is an error, as in the trigger's definition.
//! - `name:` (optional) — a kebab-case display label, never a reference.
//! - `description:` (optional) — what the trigger is for.
//! - `types:` (optional) — named types local to the trigger: its inline
//!   `$schema` can name them, and no other file can import them. `{}` is
//!   allowed.
//!
//! - `registration-mode:` (optional) — how a host registration uses the
//!   trigger. Omitted, the trigger identifies its host; the only value that
//!   may be written is `additive`, which makes it a type-only layer that never
//!   selects a host ([`RegistrationMode`]). An additive trigger must carry an
//!   open inline `$schema` mapping that only types keys: no root closure, no
//!   `required` or `default`, no `file(eager)` or `generated` property.
//!
//! `name`, `description`, `types`, and `registration-mode` are read exactly:
//! each must be written with its own YAML type, and an explicit `null` is
//! refused (omit the key).
//!
//! `kind` decides whether a file claims the envelope. A missing `kind` or any
//! other string is ordinary data; `trigger-schema`, the spelling before the
//! rename, is a [`SchemaError::TriggerRenamed`]; and a null or non-string
//! `kind` is an error rather than ordinary data. Unknown top-level keys are
//! rejected (never silently ignored). The envelope
//! performs no I/O: it validates shape, parses the match grammar, and runs
//! the vacuous-trigger lint, then hands the parsed result back to the caller.
//!
//! See the "Repository Trigger Schemas" section of
//! `darkmatter/docs/topics/schemas/definition.md`.

use serde_yaml_ng::Value as YamlValue;

use crate::errors::{AdditiveFault, SchemaError, TriggerMatchRule};

use super::grammar::{MatchConditions, parse_match_conditions};
use super::lint;

/// The `kind:` value that claims a schema-trigger envelope.
pub const ENVELOPE_KIND: &str = "schema-trigger";

/// The `kind:` spelling before the rename, rejected with no alias.
const RENAMED_KIND: &str = "trigger-schema";

/// The recognized top-level keys of a schema-trigger envelope.
const KNOWN_KEYS: &[&str] = &["kind", "name", "description", "match", "$schema", "types", REGISTRATION_MODE_KEY];

/// The envelope key that opts a trigger into a host registration mode.
pub const REGISTRATION_MODE_KEY: &str = "registration-mode";

/// The values `registration-mode` may be written with.
const REGISTRATION_MODES: &[&str] = &["additive"];

/// How a host registration uses a trigger member.
///
/// Outside a host registration (schema-root discovery, an embedded bundle)
/// the mode changes nothing: every matching trigger is an ordinary type
/// layer there, and no trigger is a host claim.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RegistrationMode {
    /// `registration-mode` omitted: a match selects the registering host.
    #[default]
    Identifying,
    /// `registration-mode: additive`: a match adds the trigger's types below
    /// whatever host the document belongs to, and selects no host.
    Additive,
}

impl RegistrationMode {
    /// The snake_case token naming the mode.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Identifying => "identifying",
            Self::Additive => "additive",
        }
    }
}

/// The pattern a trigger's or a `types`-only library's `name` must match:
/// lowercase letters, digits, and inner single dashes, starting with a
/// letter. The envelope definitions carry the same pattern.
pub const NAME_PATTERN: &str = "^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$";

/// Whether `name` is a valid display label ([`NAME_PATTERN`]).
#[must_use]
pub fn is_valid_name(name: &str) -> bool {
    let mut segments = name.split('-');
    let first_starts_with_letter = name.chars().next().is_some_and(|first| first.is_ascii_lowercase());
    first_starts_with_letter
        && segments.all(|segment| {
            !segment.is_empty() && segment.chars().all(|char| char.is_ascii_lowercase() || char.is_ascii_digit())
        })
}

/// A parsed `kind: schema-trigger` envelope.
///
/// The match payload is fully parsed and linted. The `$schema:` payload
/// reference is recorded raw — resolution (and merge-compatibility gating)
/// happens in effective-schema assembly.
#[derive(Debug, Clone, PartialEq)]
pub struct TriggerEnvelope {
    /// The parsed, lint-clean top-level match conditions (AND'd).
    pub conditions: MatchConditions,
    /// The raw `$schema:` value; `None` for a matcher-only trigger.
    pub payload: Option<YamlValue>,
    /// The display label; diagnostics show it as `name (path)`.
    pub name: Option<String>,
    pub description: Option<String>,
    /// The raw `types:` table, local to this trigger's payload; checked to
    /// parse as a table of named types.
    pub types: Option<YamlValue>,
    /// How a host registration uses the trigger.
    pub registration_mode: RegistrationMode,
}

/// Classifies and parses a `kind: schema-trigger` envelope from YAML source.
///
/// Returns `Ok(None)` when the document does not claim the envelope: it is
/// not a mapping, or its `kind` is absent or a string other than
/// `schema-trigger` and `trigger-schema`. Once the envelope is claimed, a
/// malformed payload (missing `match:`, bad match grammar, vacuous trigger,
/// unknown top-level keys, an empty or non-reference `$schema`) is a hard
/// [`SchemaError`]. A null `$schema` is an absent one: the trigger is
/// matcher-only.
///
/// Does **not** resolve the `$schema:` payload.
///
/// ## Errors
///
/// [`SchemaError::TriggerRenamed`] for `kind: trigger-schema` or `any:`;
/// [`SchemaError::TriggerMatch`] naming the field for a null or non-string
/// `kind` and every other envelope or grammar failure.
pub fn parse_trigger_envelope(value: &YamlValue) -> Result<Option<TriggerEnvelope>, SchemaError> {
    let Some(map) = value.as_mapping() else {
        return Ok(None);
    };

    match map.get(YamlValue::String("kind".into())) {
        None => return Ok(None),
        Some(YamlValue::String(kind)) if kind == ENVELOPE_KIND => {}
        Some(YamlValue::String(kind)) if kind == RENAMED_KIND => return Err(renamed_kind()),
        Some(YamlValue::String(_)) => return Ok(None),
        // A null `kind` is not ordinary data: it reads as a declaration whose
        // value was dropped, and treating it as unclaimed would hide a trigger.
        Some(YamlValue::Null) => {
            return Err(field_error(TriggerMatchRule::WrongShape { expected: "string", actual: "null" }, "kind", "must be a string such as `schema-trigger`, got null".into()));
        }
        Some(other) => {
            return Err(field_error(
                TriggerMatchRule::WrongShape { expected: "string", actual: yaml_kind(other) },
                "kind",
                format!("must be a string such as `schema-trigger`, got {}", yaml_kind(other)),
            ));
        }
    }

    // Reject unknown top-level keys. A non-string key (`42: extra`) is never
    // a known key, so it is reported too, rendered as its YAML text.
    let unknown: Vec<String> = map
        .keys()
        .filter(|key| key.as_str().is_none_or(|key| !KNOWN_KEYS.contains(&key)))
        .map(describe_key)
        .collect();
    if !unknown.is_empty() {
        return Err(SchemaError::TriggerMatch {
            rule: Box::new(TriggerMatchRule::UnknownKeys { keys: unknown.clone(), allowed: KNOWN_KEYS }),
            message: format!(
                "schema-trigger envelope supports only `kind`, `name`, `description`, `match`, `$schema`, \
                 `types`, and `registration-mode`; found unknown keys: {}",
                unknown.join(", ")
            ),
            field: None,
            span: None,
        });
    }
    let labels = labels(map)?;

    // `match:` is required.
    let match_value = map
        .get(YamlValue::String("match".into()))
        .ok_or_else(|| field_error(TriggerMatchRule::MissingKey { key: "match" }, "match", "a schema-trigger envelope requires a `match:` key".into()))?;

    let conditions = match_semantics(match_value)?;

    // A null `$schema` is an absent one: the trigger is matcher-only.
    let payload = match map.get(YamlValue::String("$schema".into())) {
        None | Some(YamlValue::Null) => None,
        // The definition's `schema(not-empty)`: an empty carrier is not a
        // way to spell "matcher-only".
        Some(payload) if is_empty_carrier(payload) => {
            return Err(field_error(
                TriggerMatchRule::Empty,
                "$schema",
                "must not be empty; omit it, or write `null`, for a matcher-only trigger".into(),
            ));
        }
        Some(payload @ (YamlValue::String(_) | YamlValue::Mapping(_) | YamlValue::Sequence(_))) => {
            Some(payload.clone())
        }
        Some(other) => {
            return Err(field_error(
                TriggerMatchRule::WrongShape { expected: "schema reference or mapping", actual: yaml_kind(other) },
                "$schema",
                format!("must be a schema reference or a schema mapping, got {}", yaml_kind(other)),
            ));
        }
    };

    if labels.registration_mode == RegistrationMode::Additive {
        additive_payload(map, payload.as_ref())?;
    }

    Ok(Some(TriggerEnvelope {
        conditions,
        payload,
        name: labels.name,
        description: labels.description,
        types: labels.types,
        registration_mode: labels.registration_mode,
    }))
}

/// Checks an additive trigger's `$schema`: present, an inline mapping, and
/// a layer that only types keys. Passive: the payload is parsed, never
/// resolved, so a property that names a type is judged as written.
///
/// ## Errors
///
/// [`SchemaError::TriggerMatch`] at `$schema`: missing or `null`
/// ([`TriggerMatchRule::MissingKey`], [`TriggerMatchRule::NullValue`]), a
/// reference or root union ([`TriggerMatchRule::WrongShape`]), or a
/// [`TriggerMatchRule::AdditivePayload`] fault.
fn additive_payload(map: &serde_yaml_ng::Mapping, payload: Option<&YamlValue>) -> Result<(), SchemaError> {
    let written = map.get(YamlValue::String("$schema".into()));
    let payload = match (written, payload) {
        (None, _) => {
            return Err(field_error(
                TriggerMatchRule::MissingKey { key: "$schema" },
                "$schema",
                "an additive trigger declares the types it adds as an inline `$schema` mapping".into(),
            ));
        }
        (Some(YamlValue::Null), _) | (_, None) => {
            return Err(field_error(
                TriggerMatchRule::NullValue,
                "$schema",
                "an additive trigger declares the types it adds; write them as an inline mapping".into(),
            ));
        }
        (_, Some(payload)) => payload,
    };
    if !payload.is_mapping() {
        let actual = yaml_kind(payload);
        return Err(field_error(
            TriggerMatchRule::WrongShape { expected: "mapping", actual },
            "$schema",
            format!("an additive trigger's `$schema` must be an inline mapping of the properties it types, got {actual}"),
        ));
    }
    // A payload that does not parse is reported, with its location, when the
    // host resolves it.
    let Ok(crate::simplified::SchemaRoot::Single(shape)) = crate::simplified::parse_yaml_schema(payload) else {
        return Ok(());
    };
    if let Some(fault) = additive_fault(&shape) {
        let (fault, property) = fault;
        let message = match (&property, fault) {
            (None, _) => "an additive trigger's root must stay open; remove `$constraints: { closed: true }`".to_string(),
            (Some(property), AdditiveFault::Required) => {
                format!("`{property}` is `required`, but an additive trigger only types keys a document writes")
            }
            (Some(property), AdditiveFault::Default) => {
                format!("`{property}` declares a `default`, but an additive trigger never writes a value")
            }
            (Some(property), _) => {
                format!("`{property}` changes the document (`eager` or `generated`), but an additive trigger only types it")
            }
        };
        return Err(field_error(TriggerMatchRule::AdditivePayload { fault, property }, "$schema", message));
    }
    Ok(())
}

/// The first rule of additive layers `shape` breaks, with the root property
/// it is about (`None` for the root itself).
fn additive_fault(shape: &crate::simplified::SchemaShape) -> Option<(AdditiveFault, Option<String>)> {
    use crate::simplified::Constraint;
    if shape.constraints.iter().any(|constraint| matches!(constraint, Constraint::Closed)) {
        return Some((AdditiveFault::Closed, None));
    }
    for (name, property) in &shape.properties {
        let atoms = match property {
            crate::simplified::PropertyDef::Single(atom) => std::slice::from_ref(atom),
            crate::simplified::PropertyDef::Union(atoms) => atoms.as_slice(),
        };
        let fault = if property.is_required() {
            Some(AdditiveFault::Required)
        } else if property.has_default() {
            Some(AdditiveFault::Default)
        } else if property.is_generated()
            || atoms.iter().any(|atom| atom.constraints.iter().any(|constraint| matches!(constraint, Constraint::Eager)))
        {
            Some(AdditiveFault::Mutation)
        } else {
            None
        };
        if let Some(fault) = fault {
            return Some((fault, Some(name.clone())));
        }
    }
    None
}

/// A trigger's `name`, `description`, `types`, and `registration-mode`, as
/// read exactly.
struct Labels {
    name: Option<String>,
    description: Option<String>,
    types: Option<YamlValue>,
    registration_mode: RegistrationMode,
}

/// Reads `map`'s labels and local types: each absent or written with its
/// own YAML type, never `null`; a `name` matching [`NAME_PATTERN`]; a
/// `types` mapping that parses as a table of named types.
fn labels(map: &serde_yaml_ng::Mapping) -> Result<Labels, SchemaError> {
    let present = |key: &str| -> Result<Option<&YamlValue>, SchemaError> {
        match map.get(YamlValue::String(key.into())) {
            None => Ok(None),
            Some(YamlValue::Null) => Err(field_error(TriggerMatchRule::NullValue, key, "must not be null; omit it instead".into())),
            Some(value) => Ok(Some(value)),
        }
    };
    let name = match present("name")? {
        None => None,
        Some(YamlValue::String(name)) if is_valid_name(name) => Some(name.clone()),
        Some(YamlValue::String(name)) => {
            return Err(field_error(
                TriggerMatchRule::InvalidName { value: name.clone() },
                "name",
                format!(
                    "`{name}` is not a kebab-case name: lowercase letters, digits, and inner single dashes, \
                     starting with a letter"
                ),
            ));
        }
        Some(other) => return Err(field_error(TriggerMatchRule::WrongShape { expected: "string", actual: yaml_kind(other) }, "name", format!("must be a string, got {}", yaml_kind(other)))),
    };
    let description = match present("description")? {
        None => None,
        Some(YamlValue::String(description)) => Some(description.clone()),
        Some(other) => return Err(field_error(TriggerMatchRule::WrongShape { expected: "string", actual: yaml_kind(other) }, "description", format!("must be a string, got {}", yaml_kind(other)))),
    };
    let types = match present("types")? {
        None => None,
        Some(types @ YamlValue::Mapping(_)) => {
            crate::simplified::parse_schema_table(types)
                .map_err(|error| field_error(TriggerMatchRule::TypeExpression { fault: error.grammar_fault().cloned().map(Box::new) }, "types", format!("is not a table of named types: {error}")))?;
            Some(types.clone())
        }
        Some(other) => {
            return Err(field_error(TriggerMatchRule::WrongShape { expected: "mapping", actual: yaml_kind(other) }, "types", format!("must be a mapping of named types, got {}", yaml_kind(other))));
        }
    };
    let registration_mode = match present(REGISTRATION_MODE_KEY)? {
        None => RegistrationMode::Identifying,
        Some(YamlValue::String(mode)) if mode == "additive" => RegistrationMode::Additive,
        Some(YamlValue::String(mode)) if mode.trim().is_empty() => {
            return Err(field_error(
                TriggerMatchRule::Empty,
                REGISTRATION_MODE_KEY,
                "must not be empty; omit it for an identifying trigger, or write `additive`".into(),
            ));
        }
        Some(YamlValue::String(mode)) => {
            return Err(field_error(
                TriggerMatchRule::InvalidValue { value: mode.clone(), allowed: REGISTRATION_MODES },
                REGISTRATION_MODE_KEY,
                format!("`{mode}` is not a registration mode; omit the key for an identifying trigger, or write `additive`"),
            ));
        }
        Some(other) => {
            return Err(field_error(
                TriggerMatchRule::WrongShape { expected: "string", actual: yaml_kind(other) },
                REGISTRATION_MODE_KEY,
                format!("must be the string `additive`, got {}", yaml_kind(other)),
            ));
        }
    };
    Ok(Labels { name, description, types, registration_mode })
}

/// Whether `payload` is a `$schema` carrier with no content: blank text, `{}`,
/// or `[]`, the values `schema(not-empty)` rejects in `schema-trigger.yaml`.
fn is_empty_carrier(payload: &YamlValue) -> bool {
    match payload {
        YamlValue::String(text) => text.trim().is_empty(),
        YamlValue::Mapping(map) => map.is_empty(),
        YamlValue::Sequence(items) => items.is_empty(),
        _ => false,
    }
}

/// Checks the meaning of a `kind: schema-trigger` document a selected
/// definition already accepted: its `match` grammar, `$path` globs, and the
/// vacuous-trigger lint, and the exact written forms of `name`,
/// `description`, and `types`, whose explicit `null` the definition cannot
/// refuse. The rest of the document's shape (its keys, whether `match` is
/// present, the `$schema` carrier) is the definition's alone, so an unknown
/// key or an absent `match` is not reported here; trigger discovery still
/// loads a trigger with [`parse_trigger_envelope`].
///
/// ## Errors
///
/// As [`parse_trigger_envelope`] for the `match` payload.
pub(crate) fn check_trigger_semantics(value: &YamlValue) -> Result<(), SchemaError> {
    if let Some(map) = value.as_mapping()
        && labels(map)?.registration_mode == RegistrationMode::Additive
    {
        let payload = map.get(YamlValue::String("$schema".into())).filter(|payload| !payload.is_null());
        additive_payload(map, payload)?;
    }
    match value.get("match") {
        Some(match_value) => match_semantics(match_value).map(|_| ()),
        None => Ok(()),
    }
}

/// The parsed, lint-clean conditions of a `match` payload.
fn match_semantics(match_value: &YamlValue) -> Result<MatchConditions, SchemaError> {
    let conditions = parse_match_conditions(match_value)?;
    lint::lint(&conditions)?;
    Ok(conditions)
}

/// The instance path, in the trigger document, of the node `error` is about:
/// the field a [`SchemaError::TriggerMatch`] or
/// [`SchemaError::TriggerRenamed`] names (`` `match[0].all[1].$path` ``
/// becomes `["match", "0", "all", "1", "$path"]`), the condition or mapping a
/// [`SchemaError::TriggerForbiddenConstraint`] or
/// [`SchemaError::TriggerMixedMapping`] is about, `match` for a vacuous
/// match expression, and the document root otherwise.
pub(crate) fn trigger_error_segments(error: &SchemaError) -> Vec<String> {
    let field = match error {
        SchemaError::TriggerMatch { .. } => error.trigger_match_field(),
        SchemaError::TriggerRenamed { field, .. }
        | SchemaError::TriggerMixedMapping { field, .. }
        | SchemaError::TriggerForbiddenConstraint { field, .. } => Some(field.as_str()),
        SchemaError::TriggerVacuousMatch => Some("match"),
        _ => None,
    };
    let Some(field) = field else {
        return Vec::new();
    };
    let mut segments = Vec::new();
    for part in field.split('.') {
        let (name, mut indexes) = part.split_once('[').map_or((part, ""), |(name, rest)| (name, rest));
        if !name.is_empty() {
            segments.push(name.to_string());
        }
        while let Some((index, rest)) = indexes.split_once(']') {
            segments.push(index.to_string());
            indexes = rest.strip_prefix('[').unwrap_or(rest);
        }
    }
    segments
}

/// The positions of one reported trigger file's text: a deferred map over
/// the text after any BOM, built at most once however many times the
/// snapshot is located against (the error's own span, then the finding's
/// line and column).
pub(crate) struct TriggerSourcePositions<'a> {
    source: &'a str,
    offset: usize,
    map: std::sync::OnceLock<crate::PositionMap>,
}

impl<'a> TriggerSourcePositions<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        let offset = if source.starts_with('\u{feff}') { '\u{feff}'.len_utf8() } else { 0 };
        Self { source, offset, map: std::sync::OnceLock::new() }
    }

    /// The byte span, in the source, of the node `error` is about (see
    /// [`trigger_error_segments`]), or of the document's mapping when that
    /// node is a top-level field it omits; `None` for an error naming no node
    /// or a source whose structure cannot be located.
    pub(crate) fn span(&self, error: &SchemaError) -> Option<std::ops::Range<usize>> {
        if let SchemaError::TriggerMatch { span: Some(span), .. } = error {
            return Some(span.clone());
        }
        let segments = trigger_error_segments(error);
        // An error naming no node (an unknown top-level key) gets no invented
        // position at the document root.
        if segments.is_empty() {
            return None;
        }
        let positions = self
            .map
            .get_or_init(|| crate::PositionMap::deferred(std::sync::Arc::from(&self.source[self.offset..])));
        let located = crate::yaml_documents::locating_problem(&segments);
        positions
            .byte_range(&located)
            // A top-level field the document omits (a missing `match`) is
            // reported at the mapping that lacks it.
            .or_else(|| match segments.as_slice() {
                [_] => positions.byte_range(&crate::yaml_documents::locating_problem(&[])),
                _ => None,
            })
            .map(|range| range.start + self.offset..range.end + self.offset)
    }

    /// The source these positions locate in.
    pub(crate) fn source(&self) -> &'a str {
        self.source
    }
}

/// The byte span, in the trigger file text `source`, of the node an error
/// of [`parse_trigger_envelope_from_str`] over that text is about: the field
/// the error names (see [`trigger_error_segments`]), so a condition in a
/// nested `all`/`group`/`none`/`min-match` list is found at its own value,
/// and an omitted top-level field (`match`) at the mapping that lacks it.
/// `None` for an error naming no node, so no position is invented at the
/// document root, and for [`SchemaError::TriggerEnvelopeYaml`], which
/// carries the parser's own line and column.
pub fn trigger_error_span(source: &str, error: &SchemaError) -> Option<std::ops::Range<usize>> {
    TriggerSourcePositions::new(source).span(error)
}

/// `error` with the byte span, in `positions`' source, of the node it is
/// about, when it is a [`SchemaError::TriggerMatch`] without one. Any other
/// error is returned unchanged.
pub(crate) fn locate_trigger_error(error: SchemaError, positions: &TriggerSourcePositions<'_>) -> SchemaError {
    // Locating any other error would build a position map only to discard it.
    if !matches!(error, SchemaError::TriggerMatch { span: None, .. }) {
        return error;
    }
    let span = positions.span(&error);
    match error {
        SchemaError::TriggerMatch { message, span: None, rule, field } => SchemaError::TriggerMatch { message, span, rule, field },
        other => other,
    }
}

/// The error for `kind: trigger-schema`.
fn renamed_kind() -> SchemaError {
    SchemaError::TriggerRenamed {
        field: "kind".into(),
        found: RENAMED_KIND.into(),
        replacement: ENVELOPE_KIND.into(),
    }
}

/// A [`SchemaError::TriggerMatch`] about envelope field `field`.
fn field_error(rule: TriggerMatchRule, field: &str, message: String) -> SchemaError {
    SchemaError::TriggerMatch { message: format!("`{field}`: {message}"), span: None, rule: Box::new(rule), field: Some(field.to_string()) }
}

fn yaml_kind(value: &YamlValue) -> &'static str {
    match value {
        YamlValue::Null => "null",
        YamlValue::Bool(_) => "boolean",
        YamlValue::Number(_) => "number",
        YamlValue::String(_) => "string",
        YamlValue::Sequence(_) => "sequence",
        YamlValue::Mapping(_) => "mapping",
        YamlValue::Tagged(_) => "tagged-value",
    }
}

/// A top-level key as the unknown-key message shows it: a string as-is,
/// anything else as its compact YAML text.
fn describe_key(key: &YamlValue) -> String {
    match key {
        YamlValue::String(text) => text.clone(),
        other => serde_yaml_ng::to_string(other)
            .map(|text| text.trim_end().replace('\n', " "))
            .unwrap_or_else(|_| format!("{other:?}")),
    }
}

/// Convenience wrapper that parses YAML source first.
///
/// Source that is not valid YAML is classified by [`claims_envelope`] before
/// the parse failure is treated as fatal: an unclaimed file is `Ok(None)`, so
/// an unrelated mid-edit YAML file in a schema root never fails trigger
/// discovery. A claimed file returns [`SchemaError::TriggerEnvelopeYaml`], or
/// [`SchemaError::TriggerRenamed`] when its claim uses `trigger-schema`.
///
/// An initial UTF-8 BOM is removed and CRLF line endings become LF before
/// parsing, because the YAML parser rejects a BOM followed by CRLF lines as a
/// multi-document stream. Reported line and column are those of the
/// normalized source: identical to the original's, except that a first-line
/// column does not count the BOM.
pub fn parse_trigger_envelope_from_str(source: &str) -> Result<Option<TriggerEnvelope>, SchemaError> {
    let source = normalized(source);
    match serde_yaml_ng::from_str::<YamlValue>(&source) {
        Ok(value) => parse_trigger_envelope(&value),
        Err(err) => match claims_envelope(&source) {
            None => Ok(None),
            Some(Claim::Renamed) => Err(renamed_kind()),
            Some(Claim::Current) => Err(yaml_error(&err)),
        },
    }
}

/// Whether `source` names the envelope in its top-level `kind`: the string
/// `schema-trigger` or `trigger-schema`, or, for text that is not valid YAML,
/// a declaration line [`claims_envelope`] can place.
///
/// Unlike [`parse_trigger_envelope`], a null or non-string `kind` claims
/// nothing. A whole YAML document is selected by its `kind` alone, so a
/// caller judging one asks this before applying the strict parse: a file
/// that never named the envelope is not a malformed trigger.
pub fn claims_trigger_envelope(source: &str) -> bool {
    let source = normalized(source);
    match serde_yaml_ng::from_str::<YamlValue>(&source) {
        Ok(value) => value
            .as_mapping()
            .and_then(|map| map.get(YamlValue::String("kind".into())))
            .and_then(YamlValue::as_str)
            .is_some_and(|kind| kind == ENVELOPE_KIND || kind == RENAMED_KIND),
        Err(_) => claims_envelope(&source).is_some(),
    }
}

/// `source` as [`parse_trigger_envelope_from_str`] parses it.
fn normalized(source: &str) -> std::borrow::Cow<'_, str> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    if source.contains('\r') { source.replace("\r\n", "\n").into() } else { source.into() }
}

/// A claimed envelope's YAML failure, with the location moved out of the text.
fn yaml_error(err: &serde_yaml_ng::Error) -> SchemaError {
    let location = err.location();
    let mut message = err.to_string();
    if let Some(location) = &location {
        // The parser's text repeats the location the variant carries.
        let suffix = format!(" at line {} column {}", location.line(), location.column());
        if let Some(at) = message.find(&suffix) {
            message.replace_range(at..at + suffix.len(), "");
        }
    }
    SchemaError::TriggerEnvelopeYaml {
        message,
        line: location.as_ref().map(|location| location.line()),
        column: location.as_ref().map(|location| location.column()),
    }
}

/// Which spelling a provable declaration line uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Claim {
    /// `kind: schema-trigger`.
    Current,
    /// `kind: trigger-schema`, rejected with the rename error.
    Renamed,
}

/// Whether source that failed to parse as YAML still declares the envelope.
///
/// A declaration is a line at column 0 reading `kind`, optional spaces, `:`,
/// then exactly `schema-trigger` or `trigger-schema` (plain, single-, or
/// double-quoted) and at most a trailing `#` comment; the first such line
/// decides. This is error recovery, not a YAML grammar: a line counts only
/// when it is provably a top-level block-mapping entry, so lines inside a
/// multi-line quoted scalar, a block scalar, or an open flow collection never
/// claim, and anything this scan cannot place is unclaimed.
fn claims_envelope(source: &str) -> Option<Claim> {
    match lexically_declared_kind(source, &[ENVELOPE_KIND, RENAMED_KIND])? {
        ENVELOPE_KIND => Some(Claim::Current),
        _ => Some(Claim::Renamed),
    }
}

/// Which of `kinds` source that failed to parse as YAML still provably
/// declares as its top-level `kind`, by the scan [`claims_envelope`]
/// describes; the first declaration line decides.
pub(crate) fn lexically_declared_kind<'k>(source: &str, kinds: &[&'k str]) -> Option<&'k str> {
    let mut scan = ClaimScan::default();
    source.lines().find_map(|line| scan.line(line, kinds))
}

/// Cross-line state of [`claims_envelope`]'s scan.
#[derive(Default)]
struct ClaimScan {
    /// The quote character of a quoted scalar still open at the end of the
    /// previous line.
    quote: Option<char>,
    /// The indentation of the node owning an open block scalar; content lines
    /// are blank or indented further. `None` with `root_block` set means the
    /// document itself is a block scalar.
    block_parent: Option<usize>,
    root_block: bool,
    /// Depth of a flow collection still open at the end of the previous line.
    flow_depth: usize,
}

impl ClaimScan {
    /// Consumes one line and reports the declaration it provably is, if any.
    fn line<'k>(&mut self, line: &str, kinds: &[&'k str]) -> Option<&'k str> {
        let indent = line.len() - line.trim_start_matches(' ').len();
        let blank = line.trim().is_empty();
        if self.root_block {
            return None;
        }
        if let Some(parent) = self.block_parent {
            if blank || indent > parent {
                return None;
            }
            self.block_parent = None;
        }
        let provably_top_level = self.quote.is_none() && self.flow_depth == 0;
        let claim = if provably_top_level { claim_line(line, kinds) } else { None };
        self.advance(line, indent);
        claim
    }

    /// Advances quote, flow, and block-scalar state across one line.
    fn advance(&mut self, line: &str, indent: usize) {
        let mut chars = line.chars().peekable();
        let mut at_scalar_start = true;
        let mut previous_space = true;
        let mut escaped = false;
        while let Some(ch) = chars.next() {
            if let Some(open) = self.quote {
                if escaped {
                    escaped = false;
                } else if open == '"' && ch == '\\' {
                    escaped = true;
                } else if ch == open {
                    if open == '\'' && chars.peek() == Some(&'\'') {
                        chars.next();
                    } else {
                        self.quote = None;
                    }
                }
                previous_space = false;
                continue;
            }
            if ch == '#' && previous_space {
                break;
            }
            match ch {
                '\'' | '"' if at_scalar_start => self.quote = Some(ch),
                '[' | '{' if at_scalar_start || self.flow_depth > 0 => self.flow_depth += 1,
                ']' | '}' if self.flow_depth > 0 => self.flow_depth -= 1,
                _ => {}
            }
            let next_is_space = chars.peek().is_none_or(|next| next.is_whitespace());
            at_scalar_start = (at_scalar_start && ch.is_whitespace())
                || (matches!(ch, ':' | '-' | '?') && next_is_space)
                || (self.flow_depth > 0 && matches!(ch, ',' | '[' | '{'));
            previous_space = ch.is_whitespace();
        }
        // A block scalar header (`|`, `>-`, `|2+`) closes the line's node.
        if self.quote.is_none() && self.flow_depth == 0 && is_block_scalar_header(line) {
            let trimmed = line.trim_start();
            if indent == 0 && (trimmed.starts_with(['|', '>']) || trimmed.starts_with("---")) {
                self.root_block = true;
            } else {
                self.block_parent = Some(indent);
            }
        }
    }
}

/// Whether the line's last value token (before any comment) is a block scalar
/// header following a value or sequence indicator, or opening the document.
fn is_block_scalar_header(line: &str) -> bool {
    let content = strip_comment(line).trim_end();
    let start = content.rfind(char::is_whitespace).map_or(0, |at| at + 1);
    let token = &content[start..];
    let mut rest = token.chars();
    if !matches!(rest.next(), Some('|' | '>')) || !rest.all(|ch| matches!(ch, '+' | '-' | '1'..='9')) {
        return false;
    }
    let before = content[..start].trim_end();
    before.is_empty() || before == "---" || before.ends_with(':') || before.ends_with('-') || before.ends_with('?')
}

/// The line up to a `#` comment that follows whitespace or starts the line.
fn strip_comment(line: &str) -> &str {
    let mut previous_space = true;
    for (at, ch) in line.char_indices() {
        if ch == '#' && previous_space {
            return &line[..at];
        }
        previous_space = ch.is_whitespace();
    }
    line
}

/// The one of `kinds` that `line` declares when it is exactly a column-0
/// `kind: <kind>` line.
fn claim_line<'k>(line: &str, kinds: &[&'k str]) -> Option<&'k str> {
    let rest = line.strip_prefix("kind")?;
    let rest = rest.trim_start_matches(' ').strip_prefix(':')?;
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let rest = rest.trim_start();
    kinds.iter().copied().find(|kind| {
        let after = [
            rest.strip_prefix(kind),
            rest.strip_prefix(&format!("'{kind}'")),
            rest.strip_prefix(&format!("\"{kind}\"")),
        ];
        after
            .into_iter()
            .flatten()
            .any(|after| {
                let trailing = after.trim_start();
                trailing.is_empty() || (after.len() > trailing.len() && trailing.starts_with('#'))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_non_trigger_document() {
        let v: YamlValue = serde_yaml_ng::from_str("$schema:\n  title: string").unwrap();
        assert!(parse_trigger_envelope(&v).unwrap().is_none());
    }

    #[test]
    fn ignores_kind_schema() {
        let v: YamlValue =
            serde_yaml_ng::from_str("kind: schema\ntypes:\n  title: string").unwrap();
        assert!(parse_trigger_envelope(&v).unwrap().is_none());
    }

    #[test]
    fn parses_minimal_envelope() {
        let v: YamlValue =
            serde_yaml_ng::from_str("kind: schema-trigger\nmatch:\n  prompt: string(required)")
                .unwrap();
        let env = parse_trigger_envelope(&v).unwrap().unwrap();
        assert_eq!(env.conditions.0.len(), 1);
        assert!(env.payload.is_none());
    }

    #[test]
    fn records_payload_raw() {
        let v: YamlValue = serde_yaml_ng::from_str(
            "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: claudine.yaml",
        )
        .unwrap();
        let env = parse_trigger_envelope(&v).unwrap().unwrap();
        assert_eq!(env.payload.as_ref().and_then(YamlValue::as_str), Some("claudine.yaml"));
    }

    #[test]
    fn rejects_missing_match() {
        let v: YamlValue =
            serde_yaml_ng::from_str("kind: schema-trigger\n$schema: claudine.yaml").unwrap();
        let err = parse_trigger_envelope(&v).unwrap_err();
        assert!(matches!(err, SchemaError::TriggerMatch { .. }));
    }

    #[test]
    fn rejects_unknown_key() {
        let v: YamlValue = serde_yaml_ng::from_str(
            "kind: schema-trigger\nmatch:\n  prompt: string(required)\nfoo: bar",
        )
        .unwrap();
        let err = parse_trigger_envelope(&v).unwrap_err();
        assert!(matches!(err, SchemaError::TriggerMatch { .. }));
    }

    #[test]
    fn rejects_non_string_top_level_keys_by_their_yaml_text() {
        for (source, shown) in [
            ("kind: schema-trigger\nmatch:\n  prompt: string(required)\n42: extra", "42"),
            ("kind: schema-trigger\nmatch:\n  prompt: string(required)\ntrue: extra", "true"),
            ("kind: schema-trigger\nmatch:\n  prompt: string(required)\n~: extra", "null"),
            ("kind: schema-trigger\nmatch:\n  prompt: string(required)\n[a, b]: extra", "- a - b"),
            ("{\"kind\": \"schema-trigger\", \"match\": {\"prompt\": \"string(required)\"}, 42: \"x\"}", "42"),
        ] {
            let v: YamlValue = serde_yaml_ng::from_str(source).unwrap();
            match parse_trigger_envelope(&v) {
                Err(SchemaError::TriggerMatch { message, .. }) => assert!(
                    message.contains("unknown keys") && message.ends_with(shown),
                    "{source:?}: {message}"
                ),
                other => panic!("{source:?} was accepted: {other:?}"),
            }
        }
    }

    #[test]
    fn rejects_vacuous_trigger() {
        let v: YamlValue =
            serde_yaml_ng::from_str("kind: schema-trigger\nmatch:\n  maybe: string").unwrap();
        let err = parse_trigger_envelope(&v).unwrap_err();
        assert!(matches!(err, SchemaError::TriggerVacuousMatch));
    }

    #[test]
    fn the_old_kind_is_a_rename_error_parsed_or_not() {
        for source in [
            "kind: trigger-schema\nmatch:\n  prompt: string(required)",
            "kind: trigger-schema\nmatch:\n  prompt: string(required)\nnotes: a: b",
        ] {
            match parse_trigger_envelope_from_str(source) {
                Err(SchemaError::TriggerRenamed { field, found, replacement }) => {
                    assert_eq!((field.as_str(), found.as_str(), replacement.as_str()), ("kind", "trigger-schema", "schema-trigger"));
                }
                other => panic!("{source:?}: {other:?}"),
            }
        }
    }

    #[test]
    fn a_null_or_non_string_kind_is_an_error_and_other_strings_are_data() {
        for (source, shown) in [("kind: null", "got null"), ("kind: 42", "got number"), ("kind: [schema-trigger]", "got sequence")] {
            let v: YamlValue = serde_yaml_ng::from_str(source).unwrap();
            match parse_trigger_envelope(&v) {
                Err(SchemaError::TriggerMatch { message, .. }) => {
                    assert!(message.starts_with("`kind`:") && message.ends_with(shown), "{source}: {message}");
                }
                other => panic!("{source:?}: {other:?}"),
            }
        }
        for source in ["kind: ''", "kind: schema", "title: x"] {
            let v: YamlValue = serde_yaml_ng::from_str(source).unwrap();
            assert!(parse_trigger_envelope(&v).unwrap().is_none(), "{source}");
        }
    }

    /// Only a string naming the envelope claims it; the shapes the strict
    /// parser rejects claim nothing.
    #[test]
    fn only_a_string_naming_the_envelope_claims_it() {
        for source in [
            "kind: schema-trigger\n",
            "kind: trigger-schema\n",
            "\u{feff}kind: 'schema-trigger'\r\nmatch: {}\r\n",
            // Not YAML, but a placeable declaration line.
            "kind: schema-trigger\nmatch: [\n",
            "kind: trigger-schema\nmatch: [\n",
        ] {
            assert!(claims_trigger_envelope(source), "{source:?}");
        }
        for source in [
            "",
            "owner: ops\n",
            "kind:\nowner: ops\n",
            "kind: null\n",
            "kind: 42\n",
            "kind: true\n",
            "kind: [schema-trigger]\n",
            "kind: {schema-trigger: x}\n",
            "kind: \"\"\n",
            "kind: inventory\n",
            "- kind: schema-trigger\n",
            "kind: inventory\nmatch: [\n",
        ] {
            assert!(!claims_trigger_envelope(source), "{source:?}");
        }
    }
}
