//! Positional-token and `--set` override parsing for composition commands.
//!
//! Inline `key=value` setters and `--set` JSON/JSON5 are merged into a single
//! override map; shorthand setters win on overlapping keys. Bare words after
//! the file become the `argv` string array, which neither source may set by
//! name.

use claudine::composition::{ARGV_KEY, OwnershipError, setter_key};
use color_eyre::eyre::Result;

#[derive(Debug, thiserror::Error)]
pub(crate) enum CallerSetterError {
    #[error("Invalid JSON/JSON5 in --set argument: {0}")]
    MalformedSet(#[source] biscuit_file::Json5Error),
    #[error("Invalid --set argument: expected a JSON object like {{\"name\":\"Alice\"}}")]
    WrongSetType(&'static str),
    #[error("Invalid setter: setter key must not be empty")]
    EmptyKey,
    #[error("missing file reference: expected exactly one file reference plus optional key=value setters")]
    MissingFile,
}

impl CallerSetterError {
    /// The refusal's code and typed facts; the template writes the
    /// explanation. Only the JSON5 parser's own words are quoted, with secrets
    /// masked, never the wrapper `Display` puts around them.
    pub(crate) fn event_detail(&self) -> (&'static str, serde_json::Value) {
        match self {
            Self::MalformedSet(error) => {
                let mut detail = serde_json::json!({"reason":"set_malformed", "option":"--set"});
                let parser = match error {
                    biscuit_file::Json5Error::Parse(parser) => Some(parser.clone()),
                    biscuit_file::Json5Error::Json(parser) => Some(parser.to_string()),
                    _ => None,
                };
                if let Some(parser) = parser {
                    detail["parser_message"] = claudine::secrets::mask_secrets(&parser).into_owned().into();
                }
                ("command/malformed", detail)
            }
            Self::WrongSetType(actual) => ("command/invalid-type", serde_json::json!({"reason":"set_not_object", "option":"--set",
                "expected_type":"object", "actual_type":actual})),
            Self::EmptyKey => ("command/invalid-value", serde_json::json!({"reason":"empty_setter_key"})),
            Self::MissingFile => ("command/invalid-value", serde_json::json!({"reason":"missing_file"})),
        }
    }
}

/// Refuse `argv` as a named parameter, from a setter or a `--set` key.
fn reject_reserved_key(key: &str) -> Result<()> {
    if key == ARGV_KEY {
        return Err(color_eyre::eyre::Report::new(OwnershipError::ReservedArgv));
    }
    Ok(())
}

/// Parse `--set` JSON/JSON5, validate it's an object, return as `serde_json::Value`.
fn parse_set_json(raw: Option<&str>) -> Result<Option<serde_json::Value>, CallerSetterError> {
    let Some(json_str) = raw else {
        return Ok(None);
    };
    let parsed = biscuit_file::Json5::from_str(json_str).map_err(CallerSetterError::MalformedSet)?;
    let value = parsed.value().clone();
    if !value.is_object() {
        return Err(CallerSetterError::WrongSetType(json_type_name(&value)));
    }
    Ok(Some(value))
}

/// Parse an inline shorthand setter value: JSON5 first, string fallback.
pub(crate) fn parse_shorthand_value(raw: &str) -> serde_json::Value {
    if raw.is_empty() {
        return serde_json::Value::String(String::new());
    }
    match biscuit_file::Json5::from_str(raw) {
        Ok(parsed) => parsed.value().clone(),
        Err(_) => serde_json::Value::String(raw.to_string()),
    }
}

/// Classify a positional token as a shorthand setter, by the shared grammar
/// ([`claudine::composition::setter_key`]).
///
/// ## Returns
/// - `None` — token is not a setter (pass through as file candidate)
/// - `Some(Err)` — an empty key (`=foo`): the grammar reads it as a bare word,
///   but among Claudine's own tokens it is almost certainly a mistyped setter
/// - `Some(Ok((key, value)))` — valid setter
pub(crate) fn parse_compose_setter(
    token: &str,
) -> Option<std::result::Result<(String, serde_json::Value), CallerSetterError>> {
    if token.starts_with('=') {
        return Some(Err(CallerSetterError::EmptyKey));
    }
    let key = setter_key(token)?;
    let value = parse_shorthand_value(&token[key.len() + 1..]);
    Some(Ok((key.to_string(), value)))
}

/// Result of classifying composition positional tokens.
#[derive(Debug, Default)]
pub(crate) struct ParsedCompositionPositionals {
    pub file_ref: Option<String>,
    pub shorthand_setters: serde_json::Map<String, serde_json::Value>,
    /// Bare words after the file, in order: the `argv` array.
    pub positionals: Vec<String>,
}

/// Classify positional tokens into an optional file reference, a setter map,
/// and the positionals that follow the file.
///
/// The first non-setter token is the file; every later one is a positional.
///
/// ## Errors
/// - empty-key setter (`=foo`)
/// - an `argv=` setter (`argv` holds positionals only)
pub(crate) fn parse_composition_positionals(
    args: &[String],
) -> Result<ParsedCompositionPositionals> {
    let mut parsed = ParsedCompositionPositionals::default();

    for token in args {
        match parse_compose_setter(token) {
            Some(Ok((key, value))) => {
                reject_reserved_key(&key)?;
                parsed.shorthand_setters.insert(key, value);
            }
            Some(Err(error)) => return Err(error.into()),
            None if parsed.file_ref.is_none() => parsed.file_ref = Some(token.clone()),
            None => parsed.positionals.push(token.clone()),
        }
    }

    Ok(parsed)
}

/// Return a stable type name for a `serde_json::Value`.
///
/// Used by `inline-compose` (and the sequence orchestrator) to construct
/// [`CompositionError::PromptPropertyWrongType`] when the frontmatter
/// `prompt` value is present but not a string.
///
/// [`CompositionError::PromptPropertyWrongType`]:
///     claudine::composition::CompositionError::PromptPropertyWrongType
pub(crate) fn json_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

/// Merge `--set` JSON with shorthand setters and the positionals. Shorthand
/// wins on overlapping keys; `argv` is set only from positionals, and only
/// when there is at least one.
///
/// ## Returns
/// - `Ok(None)` when every source is empty
/// - `Ok(Some(Value::Object(...)))` otherwise
///
/// ## Errors
/// Invalid `--set` JSON, or a `--set` object holding `argv`.
pub(crate) fn merge_set_overrides(
    raw_set: Option<&str>,
    shorthand: serde_json::Map<String, serde_json::Value>,
    positionals: Vec<String>,
) -> Result<Option<serde_json::Value>> {
    let base = parse_set_json(raw_set)?;
    let mut map = match base {
        Some(serde_json::Value::Object(m)) => m,
        Some(_) => unreachable!("parse_set_json enforces object shape"),
        None => serde_json::Map::new(),
    };
    for key in map.keys().chain(shorthand.keys()) {
        reject_reserved_key(key)?;
    }
    for (key, value) in shorthand {
        map.insert(key, value);
    }
    if !positionals.is_empty() {
        let values = positionals.into_iter().map(serde_json::Value::String).collect();
        map.insert(ARGV_KEY.to_string(), serde_json::Value::Array(values));
    }
    if map.is_empty() {
        Ok(None)
    } else {
        Ok(Some(serde_json::Value::Object(map)))
    }
}

/// What one command line supplies, projected once: its invocation setters,
/// and the selection flags a data sequence takes as fallbacks instead.
///
/// The fallbacks belong to the invoked root alone. They are applied to each
/// read of that root ([`Self::apply_to_root`]) and never to a document it
/// calls or hands off to, which receives them only as inherited fallbacks.
#[derive(Debug, Clone, Default)]
pub(crate) struct InvocationProjection {
    /// The setters every document of the invocation takes.
    pub(crate) setters: Option<serde_json::Value>,
    root_fallbacks: serde_json::Map<String, serde_json::Value>,
}

impl InvocationProjection {
    /// Put the projected fallbacks in `root`'s `default-values`, over what it
    /// authors there. A malformed authored declaration is left for the
    /// sequence validator.
    pub(crate) fn apply_to_root(&self, root: &mut claudine::composition::ResolvedCompositionSource) {
        if self.root_fallbacks.is_empty() {
            return;
        }
        let defaults = root.markdown.frontmatter_mut().as_map_mut()
            .entry("default-values".to_string())
            .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        if let Some(defaults) = defaults.as_object_mut() {
            defaults.extend(self.root_fallbacks.clone());
        }
    }

    /// `root` read again from disk, with the projected fallbacks it was
    /// first read under.
    ///
    /// ## Errors
    ///
    /// As [`claudine::composition::reload_composition_source`].
    pub(crate) fn reload_root(
        &self,
        root: &claudine::composition::ResolvedCompositionSource,
    ) -> Result<claudine::composition::ResolvedCompositionSource, claudine::composition::CompositionError> {
        let mut live = claudine::composition::reload_composition_source(root)?;
        self.apply_to_root(&mut live);
        Ok(live)
    }
}

/// Project the command line's setters and selection flags for `source`.
///
/// A flag is an invocation setter, except on a data sequence run as a
/// sequence, where it is a fallback beneath each task's own choice.
///
/// ## Errors
///
/// Invalid setters, or a flag and a setter supplying the same property.
pub(crate) fn project_caller_flags(
    shared: &super::SharedComposeArgs,
    parsed: ParsedCompositionPositionals,
    source: &claudine::composition::ResolvedCompositionSource,
    sequence: bool,
) -> Result<InvocationProjection> {
    use claudine::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt, RestoredDiagnostic};
    use serde_json::{Map, Value};

    let setters = merge_set_overrides(shared.set.as_deref(), parsed.shorthand_setters, parsed.positionals)?;
    let mut values = setters.and_then(|value| value.as_object().cloned()).unwrap_or_default();
    let flags = [
        ("agent", "--provider", shared.provider.map(|provider| provider.as_slug().to_string())),
        ("model", "--model", shared.model.clone()),
    ];
    for (key, flag, value) in &flags {
        if value.is_some() && values.contains_key(*key) {
            let message = format!("{flag} conflicts with the `{key}` setter. Supply {key} only once.");
            let mut snapshot = DiagnosticSnapshot::from_code("usage.invalid_argument", message.clone())
                .expect("usage.invalid_argument is registered");
            snapshot.detail = serde_json::json!({"argument": flag, "expected": format!("one source for {key}")});
            let occurrence = crate::output::error_walker::capture_cli_error(
                "command/invalid-value",
                serde_json::json!({"reason": "flag_setter_conflict", "option": flag, "property": key, "certain": true}),
                darkmatter::user_events::EventOrigin::Caller,
            );
            return Err(RestoredDiagnostic::from_captured_snapshot(snapshot, Some(occurrence)).into());
        }
    }
    let flags: Map<String, Value> = flags.into_iter()
        .filter_map(|(key, _, value)| value.map(|value| (key.to_string(), Value::String(value))))
        .collect();
    let mut root_fallbacks = Map::new();
    if !flags.is_empty() && sequence
        && claudine::composition::classify_document(&source.resolved_path, None)
            == Some(claudine::composition::DocumentClass::DataSequence)
    {
        root_fallbacks = flags;
    } else {
        values.extend(flags);
    }
    Ok(InvocationProjection { setters: (!values.is_empty()).then_some(Value::Object(values)), root_fallbacks })
}

/// Setters that can require a schema verdict with caller file provenance.
pub(crate) fn has_setters_beyond_selection_flags<'a>(
    shared: &super::SharedComposeArgs,
    mut keys: impl Iterator<Item = &'a String>,
) -> bool {
    keys.any(|key| match key.as_str() {
        "agent" => shared.provider.is_none(),
        "model" => shared.model.is_none(),
        _ => true,
    })
}
