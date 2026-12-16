//! Custom format and keyword validators for the schemas subsystem.
//!
//! Several darkmatter-specific schema fragments require validators beyond the
//! built-in JSON Schema vocabulary:
//!
//! - **`format: darkmatter-file`** (eager) — parses the value through
//!   [`biscuit_file::FileReference`] and confirms the resolved path exists.
//!   Resolution runs through the shared document-backed context
//!   ([`resolve_document_file_ref`]): implicit bare paths resolve
//!   prompt document directory first then the repository root, explicit
//!   `./`/`../` from the document directory only, with no launch-area fallback
//!   (D2) and no ambient-CWD read on the anchored path. This mirrors the
//!   expression path (`file_exists`/`frontmatter`) so schema validation and
//!   expression functions agree on the same `file` value. Emitted for
//!   SimplifiedSchema `file(eager)`.
//! - **`format: darkmatter-file-reference`** (lazy) — validates **syntax
//!   only** via construction-only [`biscuit_file::FileReference::new`]: a
//!   syntactically valid but not-yet-existing path passes; no resolve, no
//!   filesystem/git/env/vault lookup, no existence check. Emitted for
//!   SimplifiedSchema bare `file`.
//! - **`x-darkmatter-url-scheme`** — runs alongside `format: uri` and
//!   restricts the URL scheme to a configured list (case-insensitive).
//! - **`x-darkmatter-type-definition` / `x-darkmatter-schema`** — validate
//!   native string, mapping, or sequence carriers through the shared passive
//!   SimplifiedSchema parsers. They perform no resolution or I/O.
//! - **`format: darkmatter-yaml` / `format: darkmatter-json`** (Feature D) —
//!   the `yaml` / `json` content-format string types. The value must parse as
//!   YAML (JSON accepted, being a YAML subset) or strict JSON respectively;
//!   a native mapping/sequence/scalar is serialized to its target-format
//!   string by the schema coercion pass before it reaches the validator.
//!
//! `darkmatter-file` / `darkmatter-file-reference` are `Format`s (they see
//! only the string) and the `x-darkmatter-*` semantic validators are custom
//! `Keyword` implementations. `match(...)` is suggestion metadata carried on
//! the SimplifiedSchema atom (`Constraint::Match` → completion); it is
//! validated for each declaring root-union arm, through the
//! `x-darkmatter-match` keyword in [`super::file_match`].
//!
//! ## Examples
//!
//! ```ignore
//! use jsonschema::{Draft, options};
//! use simplified_schema::format::{
//!     register_darkmatter_formats, url_scheme_keyword_factory,
//! };
//!
//! let validator = register_darkmatter_formats(
//!     options().with_draft(Draft::Draft202012),
//!     None,
//!     None,
//!     context, // the request's `biscuit_file::FileResolutionContext`
//! )
//! .with_keyword("x-darkmatter-url-scheme", url_scheme_keyword_factory)
//! .build(&schema)?;
//! ```

use std::fmt;
use std::path::{Path, PathBuf};

use biscuit_file::{FileReference, FileReferenceError};
use jsonschema::{Keyword, ValidationError, ValidationOptions, paths::Location};
use serde_json::{Map, Value};
use url::Url;

use crate::validation::{DeclarationFault, DeclarationSubject, KeywordFault, ValidationProblem};
use crate::coercion::{ContentFormat, content_error};
use crate::file_context::resolve_document_file_ref;
use crate::simplified::types::RecordContract;
use crate::simplified::{
    Constraint, DynamicElement, DynamicKind, DynamicList, PropertyAtom, PropertyDef, SchemaArm, SchemaDeclaration, SchemaRoot, SchemaShape, SimplifiedType,
    TypeExpr, declaration_options_payload, parse_type_definition_value, serialize_property_atom,
    serialize_property_def,
};
use crate::simplified::narrowing::{ContainerAdmission, container_admission};
use crate::simplified::{MappingMode, parse_schema_declaration_located_as};

/// Format name registered for eager `file(eager)` SimplifiedSchema atoms and
/// for raw JSON Schema authors who want existence-checking.
///
/// The eager validator parses the value as a [`FileReference`], resolves it
/// through the shared document-backed context (document-first then
/// source-relative for implicit paths), and fails when the file does not exist
/// on disk.
pub const DARKMATTER_FILE_FORMAT: &str = "darkmatter-file";

/// Format name registered for lazy, syntax-only `file` references.
///
/// Emitted by SimplifiedSchema bare `file` (no `eager`). Validation is
/// construction-only via [`FileReference::new`]: a syntactically valid
/// reference passes regardless of whether the target exists, resolves, or its
/// environment/vault/git context is available. Existence checking is the eager
/// [`DARKMATTER_FILE_FORMAT`]'s job.
pub const DARKMATTER_FILE_REFERENCE_FORMAT: &str = "darkmatter-file-reference";

/// Keyword name registered for `url(scheme(...))` constraints.
pub const DARKMATTER_URL_SCHEME_KEYWORD: &str = "x-darkmatter-url-scheme";

/// Keyword emitted for the `type-definition` semantic meta-type.
pub const DARKMATTER_TYPE_DEFINITION_KEYWORD: &str = "x-darkmatter-type-definition";

/// Non-validating annotation naming the SimplifiedSchema type of a lowered
/// fragment whose JSON shape does not identify it (`alphanumeric`). Coercion
/// reads it to keep native numbers and booleans from becoming text.
pub const DARKMATTER_TYPE_ANNOTATION: &str = "x-darkmatter-type";

/// Non-validating annotation for `string(no-coerce)`. Coercion reads it to
/// keep native numbers and booleans from becoming text.
pub const DARKMATTER_NO_COERCE_ANNOTATION: &str = "x-darkmatter-no-coerce";

/// Keyword emitted for the `schema` semantic meta-type.
pub const DARKMATTER_SCHEMA_KEYWORD: &str = "x-darkmatter-schema";

/// Keyword emitted beside `"type": "integer"` for SimplifiedSchema
/// `number(integer)`, whose whole numbers must also lie below 2^64 in
/// magnitude; raw JSON Schema `integer` has no such ceiling.
pub const DARKMATTER_INTEGER_KEYWORD: &str = "x-darkmatter-integer";

/// Keyword naming the [`RecordContract`] an error record satisfies, the
/// lowered form of `$constraints: { error-record: … }`. Only a validator
/// compiled with a [`crate::validate::RecordCheck`] asserts it.
pub const DARKMATTER_ERROR_RECORD_KEYWORD: &str = "x-darkmatter-error-record";

/// Format name registered for the `yaml` content-format string type (Feature
/// D). The value must parse as valid YAML with no duplicate key; because JSON
/// is a YAML subset a JSON string is accepted too.
pub const DARKMATTER_YAML_FORMAT: &str = "darkmatter-yaml";

/// Format name registered for the `json` content-format string type (Feature
/// D). The value must parse as strict JSON: YAML-only syntax, a duplicate key,
/// and a number outside `f64` (`1e400`) are rejected.
pub const DARKMATTER_JSON_FORMAT: &str = "darkmatter-json";

/// Format name registered for the `numberlike` type, compiled as
/// `{"type": ["number", "string"], "format": "darkmatter-numberlike"}`. A
/// string must be text the conversion core admits as a number (the canonical
/// numeric-text parser, exactness check included); a regex cannot express that
/// check. Validators that ignore unknown formats accept any string.
pub const DARKMATTER_NUMBERLIKE_FORMAT: &str = "darkmatter-numberlike";

/// Format name registered for the `boolish` type, compiled as
/// `{"type": ["boolean", "string"], "format": "darkmatter-boolish"}`. A string
/// must be a boolean word (`true`/`false`, `yes`/`no`, `on`/`off`, `1`/`0`, any
/// letter case, surrounding whitespace ignored).
pub const DARKMATTER_BOOLISH_FORMAT: &str = "darkmatter-boolish";

/// Format name registered for the `expression` content-format string type
/// (feature `2026-07-12-literal-expression`). The value must parse under the
/// Darkmatter expression grammar and is **never evaluated** — validation is
/// pure `parse(value).is_ok()`.
pub const DARKMATTER_EXPRESSION_FORMAT: &str = "darkmatter-expression";

/// Format name registered for the `shell` string type. The value must contain
/// at least one non-whitespace character (Rust's `char::is_whitespace`); it is
/// never parsed as shell syntax, approved, or executed. A validator that
/// ignores unknown formats cannot enforce this check.
pub const DARKMATTER_SHELL_FORMAT: &str = "darkmatter-shell";

/// Format name registered for the `datetime` SimplifiedSchema type.
///
/// Emitted in place of JSON Schema's built-in `date-time` format, whose RFC
/// 3339 grammar **requires** a zone offset and so rejects the offset-less local
/// datetimes ISO 8601 permits (e.g. `2026-07-10T15:05:34`). This validator
/// accepts both offset-bearing and offset-less ISO 8601 datetimes while still
/// range-checking the value via `chrono` (so `2026-13-99T00:00:00` is rejected),
/// keeping validation consistent with the offset-optional detection grammar of
/// a host's type detection (such as Darkmatter's `detect` module).
pub const DARKMATTER_DATETIME_FORMAT: &str = "darkmatter-datetime";

/// Format name registered for the `time` SimplifiedSchema type.
///
/// Sibling of [`DARKMATTER_DATETIME_FORMAT`] for the `time` type, whose
/// documented contract is "time of day with **optional** timezone" — a promise
/// the built-in RFC 3339 `time` format (offset required) breaks.
pub const DARKMATTER_TIME_FORMAT: &str = "darkmatter-time";

/// Accepts an ISO 8601 datetime with an **optional** zone offset.
///
/// Offset-bearing values are validated as RFC 3339 (a strict ISO 8601 profile);
/// offset-less values are validated as a naive local datetime. Both paths parse
/// through `chrono`, so out-of-range components are rejected.
fn valid_iso8601_datetime(value: &str) -> bool {
    if chrono::DateTime::parse_from_rfc3339(value).is_ok() {
        return true;
    }
    const NAIVE_FORMATS: &[&str] = &[
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M",
    ];
    NAIVE_FORMATS
        .iter()
        .any(|fmt| chrono::NaiveDateTime::parse_from_str(value, fmt).is_ok())
}

/// Accepts an ISO 8601 time-of-day with an **optional** zone offset.
///
/// Offset-less values parse as a naive time; an offset-bearing value is
/// validated by attaching a sentinel date and reusing
/// [`valid_iso8601_datetime`].
fn valid_iso8601_time(value: &str) -> bool {
    const NAIVE_FORMATS: &[&str] = &["%H:%M:%S", "%H:%M:%S%.f", "%H:%M"];
    if NAIVE_FORMATS
        .iter()
        .any(|fmt| chrono::NaiveTime::parse_from_str(value, fmt).is_ok())
    {
        return true;
    }
    valid_iso8601_datetime(&format!("2000-01-01T{value}"))
}

/// Registers the `darkmatter-file` format on a `ValidationOptions` builder.
///
/// `base_dir`, when `Some`, is the prompt document directory: implicit bare
/// references resolve from the document directory first, then the repository root, and
/// explicit `./`/`../` from the document directory only. When `None` (the bare
/// validator API with no document anchor) the validator resolves from
/// `context`'s `cwd`; it never reads the process's directory.
///
/// `fallback` (the captured launch area) is retained for structural
/// compatibility with the validator-cache anchors but is **not** a resolution
/// input: per D2 there is no launch-area fallback for references authored inside
/// a document.
///
/// This matches the shared resolution order encoded by
/// [`resolve_document_file_ref`], so the `darkmatter-file` validator and the
/// expression path (`file_exists`/`frontmatter`) agree on the same `file`
/// value.
///
/// Splitting this out keeps validator construction in
/// [`crate::validate`] tidy and lets tests register only
/// the format without the keywords.
///
/// `jsonschema`'s `with_format` accepts `F: Fn(&str) -> bool + Send + Sync +
/// 'static`, so the anchors are captured by move into the closure — no
/// thread-local or process-global state is required.
pub fn register_darkmatter_formats(
    options: ValidationOptions,
    base_dir: Option<PathBuf>,
    fallback: Option<PathBuf>,
    context: biscuit_file::FileResolutionContext,
) -> ValidationOptions {
    register_darkmatter_formats_with(
        options,
        super::validate::FileValues::Resolved {
            base_dir,
            fallback,
            context: Box::new(context),
            callers: Default::default(),
        },
    )
}

/// Registers the formats with `format: darkmatter-file` judged as
/// `file_values` says: resolved in a request's context, or by syntax alone.
pub(crate) fn register_darkmatter_formats_with(
    options: ValidationOptions,
    file_values: super::validate::FileValues,
) -> ValidationOptions {
    options
        .with_format(DARKMATTER_FILE_FORMAT, move |value: &str| match &file_values {
            // No probe: the value is judged by its syntax, as the lazy format is.
            _ if super::validate::file_checks_unverified() => FileReference::new(value).is_ok(),
            super::validate::FileValues::Syntax => match FileReference::new(value) {
                Ok(_) => context_free_path(value).is_none_or(|path| path.exists()),
                Err(_) => false,
            },
            // A supplied occurrence names its file from the context that
            // wrote it ([`super::validate::CallerOrigins::judging`]).
            super::validate::FileValues::Resolved { base_dir, fallback, context, .. } => {
                match super::validate::text_occurrence(value) {
                    super::validate::Occurrence::Supplied(origin) => {
                        resolve_file_reference_in_context(value, None, None, &origin)
                    }
                    super::validate::Occurrence::Authored => {
                        resolve_file_reference_in_context(value, base_dir.as_deref(), fallback.as_deref(), context)
                    }
                }
                .is_ok()
            }
        })
        .with_format(DARKMATTER_FILE_REFERENCE_FORMAT, |value: &str| {
            // Lazy contract: syntax only. `FileReference::new` is
            // construction-only — no `resolve()`, no `resolve_from()`, no
            // filesystem/git/env/vault lookup, no `path.exists()` check — so a
            // syntactically valid but not-yet-existing path validates here.
            // Laziness defers *existence*, not *syntax*: a malformed reference
            // still fails.
            FileReference::new(value).is_ok()
        })
        // Content-format string types (Feature D). A `format` validator only
        // ever sees a string, so a native (mapping/sequence/scalar) value is
        // serialized to its target-format string by the schema coercion pass
        // (`super::coerce`) before it reaches here.
        // The conversion core's content check, so validation and conversion
        // agree on every text (duplicate keys, `1e400`).
        .with_format(DARKMATTER_YAML_FORMAT, |value: &str| {
            content_error(ContentFormat::Yaml, value).is_none()
        })
        .with_format(DARKMATTER_JSON_FORMAT, |value: &str| {
            content_error(ContentFormat::Json, value).is_none()
        })
        .with_format(DARKMATTER_NUMBERLIKE_FORMAT, |value: &str| {
            crate::numeric::admit_number_text(value).is_ok()
        })
        .with_format(DARKMATTER_BOOLISH_FORMAT, |value: &str| {
            crate::numeric::parse_boolean_word(value).is_some()
        })
        // The `expression` content-format string type. Parse-only and
        // side-effect-free: `parse` never evaluates functions, shell, I/O, or
        // context.
        .with_format(DARKMATTER_EXPRESSION_FORMAT, |value: &str| {
            // A stored literal token is data: its text is the final value.
            if let Some(Ok(decoded)) = crate::pending::decode_leaf(value) {
                return crate::expression::parse(&decoded).is_ok();
            }
            if is_pending_expression_value(value) {
                return true;
            }
            crate::expression::parse(value).is_ok()
        })
        // The `shell` string type: passive, never parsed or executed. Literal
        // decoding and pending-value deferral mirror `expression`.
        .with_format(DARKMATTER_SHELL_FORMAT, |value: &str| {
            let has_text = |text: &str| text.chars().any(|ch| !ch.is_whitespace());
            if let Some(Ok(decoded)) = crate::pending::decode_leaf(value) {
                return has_text(&decoded);
            }
            is_pending_expression_value(value) || has_text(value)
        })
        // ISO 8601 date/time types with an optional zone offset (the built-in
        // `date-time` / `time` formats require one; see the const docs).
        .with_format(DARKMATTER_DATETIME_FORMAT, |value: &str| {
            valid_iso8601_datetime(value)
        })
        .with_format(DARKMATTER_TIME_FORMAT, |value: &str| valid_iso8601_time(value))
}

/// True when an `expression`-typed value still holds an unresolved `$(...)`
/// shell expression or `{{ ... }}` template. Such a value is pending, not a
/// final expression, so validation defers rather than eager-failing the parse.
/// A whole-value literal token is stored data and never pending.
///
/// Lexical only: nothing is evaluated, executed, or read. Neither marker is
/// expression syntax, so deferral never masks a malformed final expression.
/// Editor analysis must call this before parsing so it defers exactly where
/// schema validation does.
pub fn is_pending_expression_value(value: &str) -> bool {
    crate::pending::holds_pending_syntax(value)
}

/// The path an absolute `value` names, which needs no context to judge;
/// `None` for a value whose meaning depends on a context (a relative, `&`,
/// `^`, `@`, `~`, vault, or `{{VAR}}` reference) or that is malformed.
///
/// Structural validators judge such a path exactly as a context-bound one
/// does and every other value by its syntax alone.
pub(crate) fn context_free_path(value: &str) -> Option<PathBuf> {
    let reference = FileReference::new(value).ok()?;
    (reference.class().kind == biscuit_file::FileReferenceKind::Absolute)
        .then(|| PathBuf::from(reference.raw()))
}

/// Outcome of a [`resolve_file_reference_in_context`] call.
///
/// Distinguishes the three ways a value can fail to resolve so error
/// reporting can target the right remediation hint (fix the syntax, fix
/// the context that prevented resolution, or point at the missing file).
#[derive(Debug)]
pub enum FileReferenceFailure {
    /// The string is not a parseable file reference (e.g. an unterminated
    /// `vault:` prefix).
    InvalidSyntax {
        /// The original input, retained for inclusion in the user-facing
        /// message.
        raw: String,
        /// The underlying parser error.
        err: FileReferenceError,
    },
    /// The reference parsed but could not be resolved against the
    /// filesystem or environment.
    Resolution {
        /// The original input, retained for inclusion in the user-facing
        /// message.
        raw: String,
        /// The underlying resolver error.
        err: FileReferenceError,
    },
    /// The reference parsed and resolved, but no file exists at the
    /// resolved path.
    NoMatch {
        /// The original input, retained for inclusion in the user-facing
        /// message.
        raw: String,
        /// The directory resolution anchored on, used to render the
        /// `while resolving from <dir>` clause. This is the document base
        /// directory for an anchored resolution; for the bare-API path with no
        /// document anchor it is the ambient process CWD (which is where that
        /// path genuinely resolves). `None` when no anchor is known.
        resolved_from: Option<PathBuf>,
    },
}

impl fmt::Display for FileReferenceFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSyntax { raw, err } => {
                write!(f, "`{raw}` is not a valid file reference: {err}")
            }
            Self::Resolution { raw, err } => {
                write!(f, "could not resolve file reference `{raw}`: {err}")
            }
            Self::NoMatch { raw, resolved_from } => {
                let message = match resolved_from {
                    Some(dir) => format!(
                        "no existing file matched reference `{raw}` while resolving from `{}`",
                        dir.display()
                    ),
                    None => format!("no existing file matched reference `{raw}`"),
                };
                f.write_str(&crate::errors::with_glob_hint(
                    message,
                    biscuit_file::ResolutionFailure::NoMatch,
                    raw,
                ))
            }
        }
    }
}

/// Parses `value` as a `FileReference`, resolves it in `file_resolution_context`
/// from `base_dir` (the context's `cwd` when `None`), and confirms the
/// resolved path exists.
///
/// The reference resolves through the shared document-backed context
/// ([`resolve_document_file_ref`]): explicit `./`/`../` from the base only,
/// implicit bare paths from the base first then the repository root, and the
/// special kinds by their existing `FileReference` semantics. There is **no**
/// launch-area fallback for these document-authored references (D2) and **no**
/// ambient-CWD read — the `_fallback` (launch-area) anchor is retained on the
/// signature only for structural compatibility with the validator-cache
/// anchors and is not a resolution input.
///
/// Returns the resolved path on success, or a [`FileReferenceFailure`]
/// distinguishing the three failure modes so callers can render a
/// situation-appropriate diagnostic.
pub fn resolve_file_reference_in_context(
    value: &str,
    base_dir: Option<&Path>,
    _fallback: Option<&Path>,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> Result<PathBuf, FileReferenceFailure> {
    let reference = FileReference::new(value).map_err(|err| FileReferenceFailure::InvalidSyntax {
        raw: value.to_string(),
        err,
    })?;
    // Document-backed: document-first then repository-relative, no launch-area
    // fallback (D2) and no ambient CWD.
    let base_dir = base_dir.unwrap_or_else(|| file_resolution_context.cwd());
    let path = resolve_document_file_ref(&reference, base_dir, file_resolution_context).map_err(|err| {
        FileReferenceFailure::Resolution {
            raw: value.to_string(),
            err,
        }
    })?;
    let resolved_from = || Some(base_dir.to_path_buf());
    let path = path.ok_or_else(|| FileReferenceFailure::NoMatch {
        raw: value.to_string(),
        resolved_from: resolved_from(),
    })?;
    if !path.exists() {
        return Err(FileReferenceFailure::NoMatch {
            raw: value.to_string(),
            resolved_from: resolved_from(),
        });
    }
    Ok(path)
}

/// Factory for the `x-darkmatter-integer` keyword; its only legal value is
/// `true`.
pub fn integer_keyword_factory<'a>(
    _parent: &'a Map<String, Value>,
    schema: &'a Value,
    _schema_path: Location,
) -> Result<Box<dyn for<'i> Keyword<'i>>, ValidationError<'a>> {
    if schema != &Value::Bool(true) {
        return Err(ValidationError::schema("x-darkmatter-integer must be true"));
    }
    Ok(Box::new(DarkmatterIntegerKeyword))
}

struct DarkmatterIntegerKeyword;

impl DarkmatterIntegerKeyword {
    fn check(instance: &Value) -> bool {
        instance
            .as_f64()
            .is_none_or(|number| number.abs() < 2f64.powi(64))
    }
}

impl<'i> Keyword<'i> for DarkmatterIntegerKeyword {
    fn validate(&self, instance: &'i Value) -> Result<(), ValidationError<'i>> {
        if Self::check(instance) {
            Ok(())
        } else {
            Err(raise(
                format!("{instance} is not a number(integer): its magnitude must be below 2^64"),
                KeywordFault::IntegerMagnitude,
            ))
        }
    }

    fn is_valid(&self, instance: &'i Value) -> bool {
        Self::check(instance)
    }
}

/// Factory for the `x-darkmatter-url-scheme` keyword.
///
/// Reads the allowed schemes from the schema value (a non-empty array of
/// strings). All schemes are lowercased on both sides before comparison.
pub fn url_scheme_keyword_factory<'a>(
    _parent: &'a Map<String, Value>,
    schema: &'a Value,
    _schema_path: Location,
) -> Result<Box<dyn for<'i> Keyword<'i>>, ValidationError<'a>> {
    let arr = schema.as_array().ok_or_else(|| {
        ValidationError::schema("x-darkmatter-url-scheme must be an array of strings")
    })?;
    if arr.is_empty() {
        return Err(ValidationError::schema(
            "x-darkmatter-url-scheme must contain at least one scheme",
        ));
    }

    let mut schemes = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let raw = item.as_str().ok_or_else(|| {
            ValidationError::schema(format!("x-darkmatter-url-scheme[{idx}] must be a string"))
        })?;
        schemes.push(raw.to_ascii_lowercase());
    }

    Ok(Box::new(DarkmatterUrlSchemeKeyword { schemes }))
}

struct DarkmatterUrlSchemeKeyword {
    schemes: Vec<String>,
}

impl DarkmatterUrlSchemeKeyword {
    fn check(&self, value: &str) -> bool {
        let Ok(url) = Url::parse(value) else {
            return false;
        };
        let scheme = url.scheme().to_ascii_lowercase();
        self.schemes.iter().any(|s| s == &scheme)
    }
}

impl<'i> Keyword<'i> for DarkmatterUrlSchemeKeyword {
    fn validate(&self, instance: &'i Value) -> Result<(), ValidationError<'i>> {
        match instance {
            Value::String(s) if self.check(s) => Ok(()),
            Value::String(s) => Err(raise(
                format!("`{s}` does not use an allowed URL scheme ({})", self.schemes.join(", ")),
                KeywordFault::UrlScheme { allowed: self.schemes.clone() },
            )),
            _ => Ok(()),
        }
    }

    fn is_valid(&self, instance: &'i Value) -> bool {
        match instance {
            Value::String(s) => self.check(s),
            _ => true,
        }
    }
}

/// Factory for the grammar-backed `x-darkmatter-type-definition` keyword.
///
/// The payload is `true` (any definition) or an options object
/// `{"forms": ["literal", "enum"], "declaredRequired": true, "container": true}`.
pub fn type_definition_keyword_factory<'a>(
    _parent: &'a Map<String, Value>,
    schema: &'a Value,
    _schema_path: Location,
) -> Result<Box<dyn for<'i> Keyword<'i>>, ValidationError<'a>> {
    let options = TypeDefinitionOptions::from_payload(schema, DARKMATTER_TYPE_DEFINITION_KEYWORD)
        .map_err(ValidationError::schema)?;
    Ok(Box::new(DarkmatterTypeDefinitionKeyword { options }))
}

/// Factory for the grammar-backed `x-darkmatter-schema` keyword.
///
/// The payload is `true` (any declaration) or an options object
/// `{"mapping": true, "property": [{"name": "kind", "declaration": …}]}`,
/// where each `declaration` is a `type-definition` payload.
pub fn schema_keyword_factory<'a>(
    _parent: &'a Map<String, Value>,
    schema: &'a Value,
    _schema_path: Location,
) -> Result<Box<dyn for<'i> Keyword<'i>>, ValidationError<'a>> {
    let options = SchemaOptions::from_payload(schema).map_err(ValidationError::schema)?;
    Ok(Box::new(DarkmatterSchemaKeyword { options }))
}

/// Judges `instance` as the value of a `type-definition` atom carrying
/// `constraints`: it must parse as one property definition and satisfy the
/// atom's declaration options (`forms`, `declared-required`, `container`). The same check
/// the lowered `x-darkmatter-type-definition` keyword makes, for a caller
/// holding the parsed atom instead of its JSON Schema.
///
/// ## Errors
///
/// The validation message when `instance` fails, or when the options cannot
/// form a payload (see [`crate::simplified::declaration_options_payload`]).
pub fn judge_type_definition(constraints: &[Constraint], instance: &Value) -> Result<(), String> {
    let payload = declaration_options_payload("<atom>", constraints).map_err(|error| error.to_string())?;
    let options = TypeDefinitionOptions::from_payload(&payload, DARKMATTER_TYPE_DEFINITION_KEYWORD)?;
    DarkmatterTypeDefinitionKeyword { options }.check(instance).map_err(|refused| refused.message)
}

/// Judges `instance` as the value of a `schema` atom carrying `constraints`:
/// it must parse as one `$schema` declaration and satisfy the atom's
/// declaration options (`mapping`, `property(...)`). The same check the
/// lowered `x-darkmatter-schema` keyword makes.
///
/// ## Errors
///
/// As [`judge_type_definition`].
pub fn judge_schema(constraints: &[Constraint], instance: &Value) -> Result<(), String> {
    let payload = declaration_options_payload("<atom>", constraints).map_err(|error| error.to_string())?;
    SchemaOptions::from_payload(&payload)?.judge(instance).map_err(|refused| refused.message)
}

/// A refused declaration: the native sentence, and the reason a host words.
struct Refused {
    message: String,
    fault: DeclarationFault,
}

impl Refused {
    /// A refusal the SimplifiedSchema parser raised.
    fn parser(error: &crate::errors::SchemaError) -> Self {
        let fault = error.grammar_fault().map_or(DeclarationFault::Unparsed, |fault| DeclarationFault::Grammar(Box::new(fault.clone())));
        Self { message: error.to_string(), fault }
    }
}

/// `subject` as the native messages name it.
fn subject_text(subject: &DeclarationSubject) -> String {
    let arm = subject.arm.map(|index| format!("root-union arm {index}: ")).unwrap_or_default();
    match &subject.property {
        Some(name) => format!("{arm}`{name}`"),
        None => "the definition".to_string(),
    }
}

thread_local! {
    /// The typed reason behind each native keyword message raised on this
    /// thread. `jsonschema` carries a custom keyword's message and nothing
    /// else, so the reason travels beside it, keyed by that message.
    static RAISED: std::cell::RefCell<Vec<(String, KeywordFault)>> = const { std::cell::RefCell::new(Vec::new()) };

    /// The problems behind each refused error record, beside its fault in
    /// [`RAISED`] and keyed by the same message.
    static RECORD_PROBLEMS: std::cell::RefCell<Vec<(String, Vec<ValidationProblem>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How many raised reasons a thread keeps; an older one is dropped.
const RAISED_LIMIT: usize = 64;

/// A custom keyword error whose reason [`raised`] returns for `message`.
pub(crate) fn raise<'i>(message: String, fault: KeywordFault) -> ValidationError<'i> {
    RAISED.with_borrow_mut(|raised| {
        raised.retain(|(known, _)| known != &message);
        if raised.len() == RAISED_LIMIT { raised.remove(0); }
        raised.push((message.clone(), fault));
    });
    ValidationError::custom(message)
}

/// The reason [`raise`] recorded for a keyword error's `message`.
pub(crate) fn raised(message: &str) -> Option<KeywordFault> {
    RAISED.with_borrow(|raised| raised.iter().rev().find(|(known, _)| known == message).map(|(_, fault)| fault.clone()))
}

/// The refusal of an error record. The message spells out every problem, so
/// two records share one message only when their problems are the same.
fn raise_record<'i>(contract: RecordContract, problems: Vec<ValidationProblem>) -> ValidationError<'i> {
    let words: Vec<String> = problems
        .iter()
        .map(|problem| if problem.path.is_empty() { problem.message.clone() } else { format!("{}: {}", problem.path, problem.message) })
        .collect();
    let message = words.join("; ");
    RECORD_PROBLEMS.with_borrow_mut(|raised| {
        raised.retain(|(known, _)| known != &message);
        if raised.len() == RAISED_LIMIT { raised.remove(0); }
        raised.push((message.clone(), problems));
    });
    raise(message, KeywordFault::ErrorRecord { contract })
}

/// The problems [`raise_record`] recorded for a keyword error's `message`,
/// with paths relative to the record.
pub(crate) fn raised_record(message: &str) -> Option<Vec<ValidationProblem>> {
    RECORD_PROBLEMS.with_borrow(|raised| raised.iter().rev().find(|(known, _)| known == message).map(|(_, problems)| problems.clone()))
}

type KeywordResult<'a> = Result<Box<dyn for<'i> Keyword<'i>>, ValidationError<'a>>;

/// Factory for the `x-darkmatter-error-record` keyword, judged by `check`.
pub(crate) fn error_record_keyword_factory(
    check: crate::validate::RecordCheck,
) -> impl for<'a> Fn(&'a Map<String, Value>, &'a Value, Location) -> KeywordResult<'a> + Send + Sync + 'static {
    move |_, schema, _| {
        let contract = schema.as_str().and_then(RecordContract::parse)
            .ok_or_else(|| ValidationError::schema(format!("{DARKMATTER_ERROR_RECORD_KEYWORD} must name a record contract")))?;
        Ok(Box::new(ErrorRecordKeyword { contract, check: check.clone() }))
    }
}

struct ErrorRecordKeyword {
    contract: RecordContract,
    check: crate::validate::RecordCheck,
}

impl<'i> Keyword<'i> for ErrorRecordKeyword {
    fn validate(&self, instance: &'i Value) -> Result<(), ValidationError<'i>> {
        let problems = (self.check)(self.contract, instance);
        if problems.is_empty() { Ok(()) } else { Err(raise_record(self.contract, problems)) }
    }

    fn is_valid(&self, instance: &'i Value) -> bool {
        (self.check)(self.contract, instance).is_empty()
    }
}

/// The `type-definition(...)` declaration options a keyword payload carries.
#[derive(Debug, Clone, Default, PartialEq)]
struct TypeDefinitionOptions {
    /// `forms(...)`: the constructors every top-level alternative may use.
    forms: Option<Vec<SimplifiedType>>,
    /// `declared-required`.
    declared_required: bool,
    /// `container`.
    container: bool,
}

/// The `schema(...)` declaration options a keyword payload carries.
#[derive(Debug, Clone, Default, PartialEq)]
struct SchemaOptions {
    mapping: bool,
    properties: Vec<(String, TypeDefinitionOptions)>,
}

/// The options object of `payload`, or `None` for the bare `true` payload.
fn options_object<'v>(
    payload: &'v Value,
    keyword: &str,
    keys: &[&str],
) -> Result<Option<&'v Map<String, Value>>, String> {
    match payload {
        Value::Bool(true) => Ok(None),
        Value::Object(map) => {
            if let Some(unknown) = map.keys().find(|key| !keys.contains(&key.as_str())) {
                return Err(format!(
                    "{keyword} has no option `{unknown}`; expected {}",
                    keys.iter().map(|key| format!("`{key}`")).collect::<Vec<_>>().join(", ")
                ));
            }
            Ok(Some(map))
        }
        _ => Err(format!("{keyword} must be true or an options object")),
    }
}

fn bool_option(map: &Map<String, Value>, keyword: &str, key: &str) -> Result<bool, String> {
    match map.get(key) {
        None => Ok(false),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(_) => Err(format!("{keyword} option `{key}` must be a boolean")),
    }
}

impl TypeDefinitionOptions {
    fn from_payload(payload: &Value, keyword: &str) -> Result<Self, String> {
        let Some(map) = options_object(payload, keyword, &["forms", "declaredRequired", "container"])? else {
            return Ok(Self::default());
        };
        let forms = match map.get("forms") {
            None => None,
            Some(Value::Array(items)) if !items.is_empty() => Some(
                items
                    .iter()
                    .map(|item| {
                        item.as_str().and_then(SimplifiedType::from_keyword).ok_or_else(|| {
                            format!("{keyword} option `forms` lists type keywords; `{item}` is not one")
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Some(_) => return Err(format!("{keyword} option `forms` must be a non-empty array of type keywords")),
        };
        Ok(Self {
            forms,
            declared_required: bool_option(map, keyword, "declaredRequired")?,
            container: bool_option(map, keyword, "container")?,
        })
    }

    /// Judges a parsed declaration. `subject` names it in messages.
    ///
    /// Parse-only: a named-type reference alternative passes `forms` and
    /// `container` provisionally, because what it denotes is known only once
    /// resolved (`crate::claims` checks `forms` then). A `literal` or `enum` alternative
    /// passes only when it denotes non-empty strings: these constructors
    /// declare names, and a numeric or boolean literal claims none.
    fn judge(&self, def: &PropertyDef, judged: &DeclarationSubject) -> Result<(), Refused> {
        let subject = subject_text(judged);
        if let Some(forms) = &self.forms {
            let alternatives = def.alternatives().unwrap_or(match def {
                PropertyDef::Single(atom) => std::slice::from_ref(atom),
                PropertyDef::Union(atoms) => atoms,
            });
            let keywords: Vec<&'static str> = forms.iter().map(|form| form.as_keyword()).collect();
            let form_fault = |found: Option<String>| DeclarationFault::Form { subject: judged.clone(), expected: keywords.clone(), found };
            let expected = keywords.iter().map(|keyword| format!("`{keyword}(...)`")).collect::<Vec<_>>();
            let expected = match expected.as_slice() {
                [one] => one.clone(),
                [first, second] => format!("{first} or {second}"),
                [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
                [] => String::new(),
            };
            for alternative in alternatives {
                match alternative_form(alternative, forms) {
                    FormVerdict::Admitted => {}
                    FormVerdict::OtherForm => {
                        return Err(Refused { message: format!("{subject} must be declared as {expected}"), fault: form_fault(None) });
                    }
                    FormVerdict::NotNonEmptyStrings => {
                        let found = serialize_property_atom(alternative);
                        return Err(Refused {
                            message: format!("{subject} must be declared as {expected}; `{found}` does not denote non-empty strings"),
                            fault: form_fault(Some(found)),
                        });
                    }
                }
            }
        }
        if self.declared_required && (!def.is_required() || def.admits_null()) {
            return Err(Refused {
                message: format!("{subject} must be declared `required`, with no alternative that admits null"),
                fault: DeclarationFault::NotRequired { subject: judged.clone() },
            });
        }
        if self.container && container_admission(def) == ContainerAdmission::NotContainer {
            let found = serialize_property_def(def);
            return Err(Refused {
                message: format!(
                    "{subject} must denote a container (an array, tuple, object, or dictionary, \
                     optionally `| null`); `{found}` does not"
                ),
                fault: DeclarationFault::NotContainer { subject: judged.clone(), found },
            });
        }
        Ok(())
    }
}

enum FormVerdict {
    Admitted,
    OtherForm,
    NotNonEmptyStrings,
}

fn alternative_form(atom: &PropertyAtom, forms: &[SimplifiedType]) -> FormVerdict {
    if atom.is_array {
        return FormVerdict::OtherForm;
    }
    let ty = match &atom.ty {
        // A reference's or a pending template type's form is judged once it
        // resolves.
        TypeExpr::Imported { .. } | TypeExpr::Slot(_) => return FormVerdict::Admitted,
        TypeExpr::Primitive(ty) if forms.contains(ty) => *ty,
        _ => return FormVerdict::OtherForm,
    };
    let names_strings = match ty {
        SimplifiedType::Literal => {
            matches!(atom.literal_value(), Some(Value::String(text)) if !text.is_empty())
        }
        SimplifiedType::Enum => atom.property_constraints().any(|constraint| match constraint {
            Constraint::Members(members) => !members.is_empty() && members.iter().all(|member| !member.is_empty()),
            // A template's literal members are judged now; its slots return
            // strings, and an empty one is a resolution error.
            Constraint::Dynamic(DynamicList { kind: DynamicKind::Members, elements, .. }) => {
                elements.iter().all(|element| !matches!(element, DynamicElement::Member(member) if member.is_empty()))
            }
            _ => false,
        }),
        _ => true,
    };
    if names_strings { FormVerdict::Admitted } else { FormVerdict::NotNonEmptyStrings }
}

impl SchemaOptions {
    fn from_payload(payload: &Value) -> Result<Self, String> {
        let keyword = DARKMATTER_SCHEMA_KEYWORD;
        let Some(map) = options_object(payload, keyword, &["mapping", "property"])? else {
            return Ok(Self::default());
        };
        let properties = match map.get("property") {
            None => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| {
                    let entry = item
                        .as_object()
                        .filter(|entry| entry.keys().all(|key| key == "name" || key == "declaration"))
                        .ok_or_else(|| {
                            format!("{keyword} option `property` entries are `{{\"name\", \"declaration\"}}` objects")
                        })?;
                    let name = entry
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|name| !name.is_empty())
                        .ok_or_else(|| format!("{keyword} option `property` entries need a non-empty `name`"))?;
                    let declaration = entry
                        .get("declaration")
                        .ok_or_else(|| format!("{keyword} option `property` entry `{name}` needs a `declaration`"))?;
                    let declaration = TypeDefinitionOptions::from_payload(
                        declaration,
                        &format!("{keyword} option `property` entry `{name}` declaration"),
                    )?;
                    Ok((name.to_string(), declaration))
                })
                .collect::<Result<Vec<_>, String>>()?,
            Some(_) => return Err(format!("{keyword} option `property` must be an array")),
        };
        Ok(Self { mapping: bool_option(map, keyword, "mapping")?, properties })
    }

    /// Judges a declaration carrier. Parse-only: a reference carrier, or a
    /// reference arm of a root union, is never followed, so `property(...)`
    /// skips it (`crate::claims` checks the resolved declaration).
    ///
    /// A `mapping` carrier is read as a table of named declarations, the way
    /// the standalone parser reads a `types` table: its own `$extends` key
    /// names a declaration rather than composing, while every entry's value
    /// is still a schema object.
    fn judge(&self, instance: &Value) -> Result<(), Refused> {
        if self.mapping && !instance.is_object() {
            let (carrier, token) = match instance {
                Value::Array(_) => ("a list", "list"),
                Value::String(_) => ("a reference", "reference"),
                Value::Null => ("null", "null"),
                Value::Bool(_) => ("a boolean", "boolean"),
                Value::Number(_) => ("a number", "number"),
                Value::Object(_) => ("a mapping", "mapping"),
            };
            return Err(Refused {
                message: format!("the declaration must be a mapping, not {carrier}"),
                fault: DeclarationFault::NotMapping { carrier: token },
            });
        }
        let mode = if self.mapping { MappingMode::Table } else { MappingMode::Object };
        let declaration = parse_schema_instance(instance, mode)?;
        if self.properties.is_empty() {
            return Ok(());
        }
        match &declaration {
            SchemaDeclaration::Reference(_) => Ok(()),
            SchemaDeclaration::Schema(SchemaRoot::Single(shape)) => self.judge_shape(shape, None),
            SchemaDeclaration::Schema(SchemaRoot::Union(arms)) => {
                arms.iter().enumerate().try_for_each(|(index, arm)| match arm {
                    SchemaArm::Inline(shape) => self.judge_shape(shape, Some(index)),
                    SchemaArm::FileRef(_) => Ok(()),
                })
            }
        }
    }

    fn judge_shape(&self, shape: &SchemaShape, arm: Option<usize>) -> Result<(), Refused> {
        for (name, options) in &self.properties {
            let Some(def) = shape.properties.get(name) else {
                let prefix = arm.map(|index| format!("root-union arm {index}: ")).unwrap_or_default();
                return Err(Refused {
                    message: format!("{prefix}the schema must declare `{name}`"),
                    fault: DeclarationFault::MissingProperty { name: name.clone(), arm },
                });
            };
            options.judge(def, &DeclarationSubject { property: Some(name.clone()), arm })?;
        }
        Ok(())
    }
}

fn yaml_of(instance: &Value) -> Result<serde_yaml_ng::Value, Refused> {
    serde_yaml_ng::to_value(instance).map_err(|error| Refused { message: error.to_string(), fault: DeclarationFault::Unparsed })
}

fn parse_type_definition_instance(instance: &Value) -> Result<PropertyDef, Refused> {
    parse_type_definition_value("<instance>", &yaml_of(instance)?).map_err(|error| Refused::parser(&error))
}

fn parse_schema_instance(instance: &Value, mode: MappingMode) -> Result<SchemaDeclaration, Refused> {
    parse_schema_declaration_located_as(&yaml_of(instance)?, mode)
        .map_err(|failure| Refused::parser(&crate::errors::SchemaError::from(failure)))
}

struct DarkmatterTypeDefinitionKeyword {
    options: TypeDefinitionOptions,
}

impl DarkmatterTypeDefinitionKeyword {
    fn check(&self, instance: &Value) -> Result<(), Refused> {
        let def = parse_type_definition_instance(instance)?;
        self.options.judge(&def, &DeclarationSubject::default())
    }
}

impl<'i> Keyword<'i> for DarkmatterTypeDefinitionKeyword {
    fn validate(&self, instance: &'i Value) -> Result<(), ValidationError<'i>> {
        self.check(instance).map_err(|refused| raise(refused.message, KeywordFault::Declaration(refused.fault)))
    }

    fn is_valid(&self, instance: &'i Value) -> bool {
        self.check(instance).is_ok()
    }
}

struct DarkmatterSchemaKeyword {
    options: SchemaOptions,
}

impl<'i> Keyword<'i> for DarkmatterSchemaKeyword {
    fn validate(&self, instance: &'i Value) -> Result<(), ValidationError<'i>> {
        self.options.judge(instance).map_err(|refused| raise(refused.message, KeywordFault::Declaration(refused.fault)))
    }

    fn is_valid(&self, instance: &'i Value) -> bool {
        self.options.judge(instance).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::{Path, PathBuf};

    /// The old context-free path anchored at the process CWD; these tests
    /// anchor the same lookups at the context's `cwd` instead.
    fn context_at(dir: &Path) -> biscuit_file::FileResolutionContext {
        biscuit_file::FileResolutionContext::new(dir)
    }

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("create temp dir")
    }

    /// An external document (a `cwd` in another repository) has no
    /// repository of its own unless a catalog supplies one: a bare reference
    /// neither borrows the request repository nor rediscovers the child's.
    /// The request repository stays reachable through the launch `@` scope.
    #[cfg(feature = "file")]
    #[test]
    fn eager_file_validation_of_an_external_document_keeps_only_the_launch_scope() {
        let request_repo = temp_dir();
        let nested_repo = temp_dir();
        std::fs::create_dir_all(request_repo.path().join(".git")).unwrap();
        std::fs::create_dir_all(nested_repo.path().join(".git")).unwrap();
        std::fs::create_dir_all(nested_repo.path().join("docs")).unwrap();
        let request_target = request_repo.path().join("spec.md");
        std::fs::write(&request_target, "request").unwrap();
        std::fs::write(nested_repo.path().join("spec.md"), "child decoy").unwrap();
        let context = biscuit_file::FileResolutionContext::new(request_repo.path())
            .with_repository_root(request_repo.path())
            .for_trusted_external_cwd(nested_repo.path().join("docs"));
        assert_eq!(context.repository_root(), None);

        let bare = resolve_file_reference_in_context(
            "spec.md",
            Some(&nested_repo.path().join("docs")),
            None,
            &context,
        );
        assert!(matches!(bare, Err(FileReferenceFailure::NoMatch { .. })), "{bare:?}");

        let magic = resolve_file_reference_in_context(
            "@spec.md",
            Some(&nested_repo.path().join("docs")),
            None,
            &context,
        )
        .unwrap();
        assert_eq!(magic, request_target);
    }

    #[test]
    fn iso8601_datetime_accepts_offset_optional_and_rejects_garbage() {
        // Offset-less local datetime — valid ISO 8601, rejected by RFC 3339.
        assert!(valid_iso8601_datetime("2026-07-10T15:05:34"));
        assert!(valid_iso8601_datetime("2026-07-10T15:05"));
        // Offset-bearing forms.
        assert!(valid_iso8601_datetime("2026-07-10T15:05:34Z"));
        assert!(valid_iso8601_datetime("2026-07-10T15:05:34+01:00"));
        assert!(valid_iso8601_datetime("2026-07-10T15:05:34.123Z"));
        // Range-checked: impossible components are rejected, not merely matched.
        assert!(!valid_iso8601_datetime("2026-13-99T25:61:61"));
        assert!(!valid_iso8601_datetime("not-a-datetime"));
        assert!(!valid_iso8601_datetime("2026-07-10"));
    }

    #[test]
    fn iso8601_time_accepts_offset_optional_and_rejects_garbage() {
        assert!(valid_iso8601_time("15:05:34"));
        assert!(valid_iso8601_time("15:05"));
        assert!(valid_iso8601_time("15:05:34Z"));
        assert!(valid_iso8601_time("15:05:34+01:00"));
        assert!(!valid_iso8601_time("25:61:61"));
        assert!(!valid_iso8601_time("noon"));
    }

    #[cfg(feature = "file")]
    #[test]
    fn file_format_accepts_existing_file() {
        let dir = temp_dir();
        let path = dir.path().join("README.md");
        std::fs::write(&path, b"x").unwrap();
        assert!(resolve_file_reference_in_context("./README.md", None, None, &context_at(dir.path())).is_ok());
    }

    #[test]
    fn file_format_rejects_missing_file() {
        let dir = temp_dir();
        assert!(
            resolve_file_reference_in_context(
                "./does-not-exist.md",
                None,
                None,
                &context_at(dir.path()),
            )
            .is_err()
        );
    }

    #[test]
    fn lazy_reference_format_accepts_missing_file() {
        // Eager sibling of `file_format_rejects_missing_file`: the lazy,
        // syntax-only validator accepts a syntactically valid, not-yet-existing
        // path (no resolve, no existence check).
        assert!(FileReference::new("./does-not-exist.md").is_ok());
    }

    #[cfg(feature = "file")]
    #[test]
    fn raw_json_schema_format_compat_eager_vs_lazy() {
        // Raw JSON Schema compatibility contract: `format: darkmatter-file`
        // stays eager (rejects a missing file), while
        // `format: darkmatter-file-reference` is lazy syntax-only (accepts the
        // same missing path, rejects only malformed syntax). Raw JSON Schema
        // authors keep the established eager `darkmatter-file` semantics.
        let dir = temp_dir();
        std::fs::write(dir.path().join("exists.md"), b"x").unwrap();

        let build = |format: &str| {
            register_darkmatter_formats(
                jsonschema::options().with_draft(jsonschema::Draft::Draft202012),
                None,
                None,
                context_at(dir.path()),
            )
            .should_validate_formats(true)
            .build(&json!({ "type": "string", "format": format }))
            .expect("validator builds")
        };
        let eager = build(DARKMATTER_FILE_FORMAT);
        let lazy = build(DARKMATTER_FILE_REFERENCE_FORMAT);

        let missing = json!("./missing.md");
        let existing = json!("./exists.md");
        // The empty string is rejected at `FileReference` parse time — the
        // canonical malformed-syntax input.
        let malformed = json!("");

        assert!(!eager.is_valid(&missing), "eager rejects missing");
        assert!(eager.is_valid(&existing), "eager accepts existing");
        assert!(lazy.is_valid(&missing), "lazy accepts missing");
        assert!(lazy.is_valid(&existing), "lazy accepts existing");
        assert!(!lazy.is_valid(&malformed), "lazy rejects malformed syntax");
        assert!(!eager.is_valid(&malformed), "eager rejects malformed syntax");
    }

    #[test]
    fn lazy_reference_format_accepts_missing_path_that_eager_rejects() {
        // Phase 2 checkpoint: the same syntactically valid, not-yet-existing
        // path passes the lazy `darkmatter-file-reference` validator and fails
        // the eager `darkmatter-file` validator. Built through
        // `register_darkmatter_formats` so both closures are exercised exactly
        // as the production validator wires them.
        let dir = temp_dir();
        let missing = serde_json::json!("./not-created-yet.md");

        let build = |format: &str| {
            register_darkmatter_formats(
                jsonschema::options().with_draft(jsonschema::Draft::Draft202012),
                None,
                None,
                context_at(dir.path()),
            )
            .should_validate_formats(true)
            .build(&json!({ "type": "string", "format": format }))
            .expect("validator builds")
        };

        let lazy = build(DARKMATTER_FILE_REFERENCE_FORMAT);
        let eager = build(DARKMATTER_FILE_FORMAT);

        assert!(
            lazy.is_valid(&missing),
            "lazy darkmatter-file-reference must accept a syntactically valid missing path",
        );
        assert!(
            !eager.is_valid(&missing),
            "eager darkmatter-file must reject a missing path",
        );

        // Laziness defers existence, not syntax: both reject malformed input
        // (an empty reference string).
        let malformed = serde_json::json!("");
        assert!(!lazy.is_valid(&malformed), "lazy must reject malformed syntax");
        assert!(!eager.is_valid(&malformed), "eager must reject malformed syntax");
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolve_file_reference_returns_path_for_existing_file() {
        let dir = temp_dir();
        let path = dir.path().join("README.md");
        std::fs::write(&path, b"x").unwrap();
        let resolved = resolve_file_reference_in_context("./README.md", None, None, &context_at(dir.path())).expect("should resolve");
        // On macOS the temp dir is exposed under both /var/folders/... and
        // /private/var/folders/... depending on how the path is rooted, so
        // compare existence and the trailing component rather than full
        // string equality.
        assert!(resolved.exists());
        assert_eq!(resolved.file_name(), path.file_name());
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolve_file_reference_reports_missing_file() {
        let dir = temp_dir();
        let err = resolve_file_reference_in_context("./does-not-exist.md", None, None, &context_at(dir.path()))
            .expect_err("should fail with NoMatch");
        let rendered = err.to_string();
        assert!(
            rendered.contains("no existing file matched reference"),
            "rendered: {rendered}"
        );
        assert!(rendered.contains("`./does-not-exist.md`"), "rendered: {rendered}");
        assert!(rendered.contains("while resolving from"), "rendered: {rendered}");
        assert!(matches!(err, FileReferenceFailure::NoMatch { resolved_from: Some(_), .. }));
    }

    #[test]
    fn resolve_file_reference_reports_invalid_syntax() {
        // Empty input is rejected at parse time.
        let err = resolve_file_reference_in_context("", None, None, &context_at(&std::env::temp_dir())).expect_err("should fail with InvalidSyntax");
        let rendered = err.to_string();
        assert!(
            rendered.contains("is not a valid file reference"),
            "rendered: {rendered}"
        );
        assert!(rendered.contains("``"), "rendered: {rendered}");
        assert!(matches!(err, FileReferenceFailure::InvalidSyntax { .. }));
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolve_file_reference_reports_resolution_error_for_unset_env_var() {
        let dir = temp_dir();
        let var_name = "DARKMATTER_TEST_UNSET_ENV_REF_98765";
        // The context's environment, not the process's, is consulted; an
        // empty one leaves the variable unset without mutating the process.
        let context = context_at(dir.path()).with_env(std::collections::HashMap::new());
        let raw = format!("{{{{{var_name}}}}}/notes.md");
        let err = resolve_file_reference_in_context(&raw, None, None, &context)
            .expect_err("should fail with Resolution");
        let rendered = err.to_string();
        assert!(
            rendered.contains("could not resolve file reference"),
            "rendered: {rendered}"
        );
        assert!(rendered.contains(&format!("`{raw}`")), "rendered: {rendered}");
        assert!(
            rendered.contains(&format!("environment variable `{var_name}` is not set")),
            "rendered: {rendered}"
        );
        assert!(matches!(err, FileReferenceFailure::Resolution { .. }));
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolve_file_reference_reports_resolution_error_for_unconfigured_vault() {
        let dir = temp_dir();
        let err = resolve_file_reference_in_context("vault:notes/today.md", None, None, &context_at(dir.path()))
            .expect_err("should fail with Resolution");
        let rendered = err.to_string();
        assert!(
            rendered.contains("could not resolve file reference"),
            "rendered: {rendered}"
        );
        assert!(rendered.contains("`vault:notes/today.md`"), "rendered: {rendered}");
        assert!(
            rendered.contains("vault reference used without any configured vault roots"),
            "rendered: {rendered}"
        );
        assert!(matches!(err, FileReferenceFailure::Resolution { .. }));
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolve_file_reference_no_match_for_missing_absolute_path() {
        let dir = temp_dir();
        // An absolute path on this host: `/tmp/...` is foreign on Windows.
        let raw = biscuit_file::to_forward_slash_string(&dir.path().join("darkmatter-test-missing-absolute-xyz.md"));
        let raw = raw.as_str();
        let err = resolve_file_reference_in_context(raw, None, None, &context_at(dir.path())).expect_err("should fail with NoMatch");
        let rendered = err.to_string();
        assert!(
            rendered.contains("no existing file matched reference"),
            "rendered: {rendered}"
        );
        assert!(rendered.contains(&format!("`{raw}`")), "rendered: {rendered}");
        // The contract does not fabricate a candidate absolute path; it only
        // reports the raw reference and the resolution directory.
        assert!(!rendered.contains("/darkmatter-test-missing-absolute-xyz.md "), "rendered: {rendered}");
        assert!(matches!(err, FileReferenceFailure::NoMatch { resolved_from: Some(_), .. }));
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolve_file_reference_no_match_for_missing_magic_path() {
        let dir = temp_dir();
        let raw = "@darkmatter-test-missing-magic-xyz.md";
        let err = resolve_file_reference_in_context(raw, None, None, &context_at(dir.path())).expect_err("should fail with NoMatch");
        let rendered = err.to_string();
        assert!(
            rendered.contains("no existing file matched reference"),
            "rendered: {rendered}"
        );
        assert!(rendered.contains(&format!("`{raw}`")), "rendered: {rendered}");
        assert!(!rendered.contains("darkmatter-test-missing-magic-xyz.md "), "rendered: {rendered}");
        assert!(matches!(err, FileReferenceFailure::NoMatch { .. }));
    }

    #[test]
    fn resolve_file_reference_rejects_removed_package_sigil() {
        let dir = temp_dir();
        let raw = "!darkmatter-test-missing-package-xyz.md";
        let err = resolve_file_reference_in_context(raw, None, None, &context_at(dir.path()))
            .expect_err("removed package sigil should fail parsing");
        let rendered = err.to_string();
        assert!(
            rendered.contains("removed") && rendered.contains('^'),
            "rendered: {rendered}"
        );
        assert!(rendered.contains(&format!("`{raw}`")), "rendered: {rendered}");
        assert!(matches!(err, FileReferenceFailure::InvalidSyntax { .. }));
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolve_file_reference_no_match_for_missing_recursive_path() {
        let dir = temp_dir();
        let raw = "%darkmatter-test-missing-recursive-xyz.md";
        let err = resolve_file_reference_in_context(raw, None, None, &context_at(dir.path())).expect_err("should fail with NoMatch");
        let rendered = err.to_string();
        assert!(
            rendered.contains("no existing file matched reference"),
            "rendered: {rendered}"
        );
        assert!(rendered.contains(&format!("`{raw}`")), "rendered: {rendered}");
        assert!(!rendered.contains("darkmatter-test-missing-recursive-xyz.md "), "rendered: {rendered}");
        assert!(matches!(err, FileReferenceFailure::NoMatch { resolved_from: Some(_), .. }));
    }

    #[test]
    fn file_reference_failure_no_match_omits_resolved_from_when_unknown() {
        let resolved_from: Option<PathBuf> = None;
        let failure = FileReferenceFailure::NoMatch {
            raw: "./x".to_string(),
            resolved_from,
        };
        let rendered = failure.to_string();
        assert_eq!(
            rendered,
            "no existing file matched reference `./x`",
        );
    }

    #[test]
    fn url_scheme_keyword_accepts_match() {
        let parent = Map::new();
        let kw =
            url_scheme_keyword_factory(&parent, &json!(["https", "http"]), Location::default())
                .unwrap();
        assert!(kw.is_valid(&Value::String("https://example.com".into())));
        assert!(kw.is_valid(&Value::String("HTTP://example.com".into())));
        assert!(!kw.is_valid(&Value::String("ftp://example.com".into())));
    }

    #[test]
    fn url_scheme_keyword_rejects_non_url() {
        let parent = Map::new();
        let kw =
            url_scheme_keyword_factory(&parent, &json!(["https"]), Location::default()).unwrap();
        assert!(!kw.is_valid(&Value::String("not a url".into())));
    }

    #[test]
    fn url_scheme_keyword_rejects_empty_arr() {
        let parent = Map::new();
        let empty = json!([]);
        let err = url_scheme_keyword_factory(&parent, &empty, Location::default())
            .err()
            .expect("expected factory error");
        assert!(err.to_string().contains("at least one scheme"));
    }
}

/// End-to-end coverage for the schema-plus content-format string types
/// (`darkmatter/features/2026-07-08-schema-plus/`, Feature D). Each exercises
/// the public parse → convert → coerce → validate path — the same order
/// [`crate::EffectiveSchema::validate`] runs, so a native
/// value is serialized by the coercion pass before the `format` validator sees
/// it.
#[cfg(test)]
mod schema_plus_content_formats {
    use serde_json::{Value, json};

    /// Runs the effective-schema validation path for a one-line SimplifiedSchema
    /// body against `instance`: convert, coerce a transient copy, then validate.
    /// Returns `true` when the coerced instance validates.
    fn accepts(schema_yaml: &str, instance: &Value) -> bool {
        let v: serde_yaml_ng::Value = serde_yaml_ng::from_str(schema_yaml).expect("yaml");
        let schema =
            crate::simplified::parse_yaml_schema(&v).expect("parse schema");
        let json = crate::simplified::to_json_schema(&schema).expect("convert");
        let coerced = crate::coerce::coerce_frontmatter(&json, instance);
        let validator = crate::validate::build_structural_validator(&json)
            .expect("build validator");
        validator.is_valid(&coerced.value)
    }

    #[test]
    fn yaml_accepts_yaml_string() {
        assert!(accepts(
            "frontmatter: yaml",
            &json!({ "frontmatter": "title: Foo\ntags: [a, b]" })
        ));
    }

    #[test]
    fn yaml_accepts_json_string() {
        assert!(accepts(
            "frontmatter: yaml",
            &json!({ "frontmatter": "{\"title\": \"Foo\"}" })
        ));
    }

    #[test]
    fn yaml_accepts_native_mapping() {
        assert!(accepts(
            "frontmatter: yaml",
            &json!({ "frontmatter": { "title": "Foo", "tags": ["a", "b"] } })
        ));
    }

    #[test]
    fn yaml_rejects_malformed() {
        assert!(!accepts(
            "frontmatter: yaml",
            &json!({ "frontmatter": "key: [unterminated" })
        ));
    }

    #[test]
    fn json_rejects_yaml_only() {
        assert!(!accepts("config: json", &json!({ "config": "title: Foo" })));
    }

    #[test]
    fn json_accepts_json_string() {
        assert!(accepts(
            "config: json",
            &json!({ "config": "{\"title\": \"Foo\"}" })
        ));
    }

    #[test]
    fn pending_expression_values_are_classified_lexically() {
        use super::super::format::is_pending_expression_value;
        for pending in ["{{ x }}", "a == {{ x }}", "$(date)", "x == $(cmd", "{{ not ( valid }}"] {
            assert!(is_pending_expression_value(pending), "{pending:?}");
        }
        for final_value in ["a == b", "a ((", "", "$ (x)", "{ {x} }", "{x: 1}"] {
            assert!(!is_pending_expression_value(final_value), "{final_value:?}");
        }
        // A stored literal token is data, whatever it holds; a malformed one
        // stays pending so composition reports it.
        let token = crate::pending::encode("{{ x }} && $(cmd)");
        assert!(!is_pending_expression_value(&token));
        assert!(is_pending_expression_value("{{!data:v9:YQ}}"));
    }

    #[test]
    fn expression_validation_parses_the_text_a_literal_token_holds() {
        use crate::pending::encode;
        assert!(accepts("when: expression", &json!({ "when": encode("a == b") })));
        assert!(!accepts("when: expression", &json!({ "when": encode("a ((") })));
        assert!(!accepts("when: expression", &json!({ "when": encode("{{ x }}") })));
    }

    #[test]
    fn expression_validation_defers_exactly_on_pending_values() {
        use super::super::format::is_pending_expression_value;
        // Malformed-but-pending values are accepted; a malformed final value
        // is not, so the deferral cannot hide a real defect.
        for (value, accepted) in [
            ("{{ x ( }}", true),
            ("$(broken ((", true),
            ("a && {{ flag }}", true),
            ("ctx.area ? 'a' : 'b'", true),
            ("a ((", false),
        ] {
            assert_eq!(
                accepts("when: expression", &json!({ "when": value })),
                accepted,
                "{value:?}"
            );
            assert_eq!(
                is_pending_expression_value(value),
                accepted && value != "ctx.area ? 'a' : 'b'",
                "{value:?}"
            );
        }
    }

    /// The `{ frontmatter: yaml }` union arm from `example.yaml`'s `invocation`
    /// union (Phase 5 validation checkpoint): the string arm accepts a plain
    /// expression string, and the inline-object arm accepts both an authored
    /// YAML string and a native mapping (coerced to a YAML string).
    #[test]
    fn frontmatter_yaml_union_arm_accepts_string_and_native_mapping() {
        let schema = "invocation:\n    - string(required)\n    - { frontmatter: yaml }\n";
        // Plain string invocation → string arm.
        assert!(accepts(schema, &json!({ "invocation": "as_csv(list)" })));
        // Frontmatter block authored as a YAML string → inline-object arm.
        assert!(accepts(
            schema,
            &json!({ "invocation": { "frontmatter": "list: [1, 2, 3]" } })
        ));
        // Frontmatter block as a native mapping → coerced to a YAML string.
        assert!(accepts(
            schema,
            &json!({ "invocation": { "frontmatter": { "list": [1, 2, 3] } } })
        ));
    }
}
