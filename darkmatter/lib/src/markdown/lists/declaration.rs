//! An authored list as written: where it is declared ([`ListSource`]), its
//! rows, `template`, `$state`, and (built-in lists only) caller
//! requirements, with the raw structural checks every consumer shares.
//!
//! Two entry points build a [`ListDeclaration`]: [`ListDeclaration::from_document`]
//! for a whole YAML document whose kind selected a list, and
//! [`ListDeclaration::from_parts`] for an owner a host already selected
//! (Claudine's formal sequence). Both run the same checks, and
//! [`structural_findings`] runs them over a document without stopping, for
//! passive validation. Nothing here reads a file or evaluates a template.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};

use super::error::{ListError, ListErrorCode, ListReason};
use super::policy::{BUILTIN_ROWS_PROPERTY, RowKeyPolicy};
use crate::markdown::compose::expression::{AuthoredMode, prepare_value};

/// The template key.
pub const TEMPLATE_KEY: &str = "template";
/// The row-state schema key.
pub const STATE_KEY: &str = "$state";
/// The caller-requirement key of the built-in `kind: list`.
pub const REQUIREMENTS_KEY: &str = "$schema";

/// The root keys a built-in `kind: list` document admits.
pub const BUILTIN_ROOT_KEYS: [&str; 9] =
    ["kind", "list", "template", "$state", "$schema", "title", "description", "tags", "metadata"];

/// Where a list is declared: the declaring file and the RFC 6901 pointer of
/// the mapping that owns the rows and declarations (`""` for a document
/// root, `/sequence/1` for a host's nested container).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListSource {
    path: PathBuf,
    owner: String,
    rows_key: String,
}

/// One RFC 6901 reference token.
#[must_use]
pub fn pointer_token(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

#[allow(missing_docs)]
impl ListSource {
    /// A list owned by the mapping at `owner` (an RFC 6901 pointer) in
    /// `path`, keeping its rows under `rows_key`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>, owner: impl Into<String>, rows_key: impl Into<String>) -> Self {
        Self { path: path.into(), owner: owner.into(), rows_key: rows_key.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The pointer of the owning mapping.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    #[must_use]
    pub fn rows_key(&self) -> &str {
        &self.rows_key
    }

    /// The pointer of the owner's `key`.
    #[must_use]
    pub fn declaration(&self, key: &str) -> String {
        format!("{}/{}", self.owner, pointer_token(key))
    }

    /// The pointer of the rows array.
    #[must_use]
    pub fn rows(&self) -> String {
        self.declaration(&self.rows_key)
    }

    /// The pointer of the zero-based authored row `index`.
    #[must_use]
    pub fn row(&self, index: usize) -> String {
        format!("{}/{index}", self.rows())
    }

    /// The pointer of `key` in the zero-based authored row `index`.
    #[must_use]
    pub fn row_field(&self, index: usize, key: &str) -> String {
        format!("{}/{}", self.row(index), pointer_token(key))
    }

    /// The pointer of the template default for `key`.
    #[must_use]
    pub fn template_field(&self, key: &str) -> String {
        format!("{}/{}", self.declaration(TEMPLATE_KEY), pointer_token(key))
    }

    /// A `code` failure located in this source at `property`.
    pub(crate) fn error(&self, code: ListErrorCode, property: impl Into<String>, message: impl Into<String>) -> ListError {
        ListError::new(code, message).with_source(self.path.clone()).at(property)
    }
}

/// Which list kind a document was selected as.
#[derive(Debug, Clone)]
pub enum ListKind {
    /// The built-in `kind: list`: a closed root with optional caller
    /// requirements.
    Builtin,
    /// A host's registered list kind: its own root contract (judged by the
    /// kind's schema) and row-key policy. Its root `$schema` is the
    /// document schema, never read as list requirements.
    Registered(Arc<RowKeyPolicy>),
}

impl ListKind {
    /// The kind's rows property.
    #[must_use]
    pub fn rows_property(&self) -> &str {
        match self {
            Self::Builtin => BUILTIN_ROWS_PROPERTY,
            Self::Registered(policy) => policy.rows_property(),
        }
    }

    fn policy(&self) -> Arc<RowKeyPolicy> {
        match self {
            Self::Builtin => Arc::new(RowKeyPolicy::builtin()),
            Self::Registered(policy) => Arc::clone(policy),
        }
    }
}

/// An authored list whose structure passed the raw checks.
#[derive(Debug, Clone)]
pub struct ListDeclaration {
    source: ListSource,
    policy: Arc<RowKeyPolicy>,
    rows: Vec<Value>,
    template: Option<Map<String, Value>>,
    state: Option<Value>,
    requirements: Option<Value>,
}

/// The parts of a list a host already selected from its own document.
#[derive(Debug, Clone)]
pub struct ListParts {
    pub source: ListSource,
    pub policy: Arc<RowKeyPolicy>,
    /// The authored rows property, `None` when it is not written.
    pub rows: Option<Value>,
    pub template: Option<Value>,
    pub state: Option<Value>,
    /// Caller requirements, when the owner declares any.
    pub requirements: Option<Value>,
}

#[allow(missing_docs)]
impl ListDeclaration {
    /// The list a whole YAML document of `kind` declares.
    ///
    /// ## Errors
    ///
    /// The first structural failure, in the order root, declarations: a row
    /// is judged when it is rendered.
    pub fn from_document(root: &Map<String, Value>, path: &Path, kind: &ListKind) -> Result<Self, ListError> {
        let policy = kind.policy();
        let source = ListSource::new(path, "", policy.rows_property());
        if matches!(kind, ListKind::Builtin) {
            check_builtin_root(root, &source, &mut Err)?;
        }
        if let Some(error) = misplaced_rows_key(root, path, kind) {
            return Err(error);
        }
        let requirements = match kind {
            ListKind::Builtin => root.get(REQUIREMENTS_KEY).cloned(),
            ListKind::Registered(_) => None,
        };
        let parts = ListParts {
            rows: root.get(policy.rows_property()).cloned(),
            template: root.get(TEMPLATE_KEY).cloned(),
            state: root.get(STATE_KEY).cloned(),
            requirements,
            source,
            policy,
        };
        Self::from_parts(parts)
    }

    /// The list `parts` describe.
    ///
    /// ## Errors
    ///
    /// The first structural failure of the rows property or a declaration.
    pub fn from_parts(parts: ListParts) -> Result<Self, ListError> {
        let ListParts { source, policy, rows, template, state, requirements } = parts;
        let rows = check_rows_property(rows.as_ref(), &source, &mut Err)?.cloned().unwrap_or_default();
        let template = check_declarations(template.as_ref(), state.as_ref(), requirements.as_ref(), &source, &policy, &mut Err)?;
        Ok(Self { source, policy, rows, template, state, requirements })
    }

    #[must_use]
    pub fn source(&self) -> &ListSource {
        &self.source
    }

    #[must_use]
    pub fn policy(&self) -> &Arc<RowKeyPolicy> {
        &self.policy
    }

    /// The authored rows.
    #[must_use]
    pub fn rows(&self) -> &[Value] {
        &self.rows
    }

    #[must_use]
    pub fn template(&self) -> Option<&Map<String, Value>> {
        self.template.as_ref()
    }

    /// The `$state` declaration.
    #[must_use]
    pub fn state(&self) -> Option<&Value> {
        self.state.as_ref()
    }

    /// The caller requirements (a built-in list's `$schema`).
    #[must_use]
    pub fn requirements(&self) -> Option<&Value> {
        self.requirements.as_ref()
    }
}

/// Every structural failure of the list `root` declares, in source order:
/// the root, the declarations, then each row. A row's missing name is
/// reported only when no template default can supply one. Nothing is read
/// or evaluated, so a requirement or a finished row's state is never judged.
#[must_use]
pub fn structural_findings(root: &Map<String, Value>, path: &Path, kind: &ListKind) -> Vec<ListError> {
    let policy = kind.policy();
    let source = ListSource::new(path, "", policy.rows_property());
    let mut findings = Vec::new();
    let mut collect = |error| {
        findings.push(error);
        Ok(())
    };
    if matches!(kind, ListKind::Builtin) {
        let _ = check_builtin_root(root, &source, &mut collect);
    }
    // The misplaced key stands for the rows the kind's own key lacks.
    let rows = match misplaced_rows_key(root, path, kind) {
        Some(error) => {
            let _ = collect(error);
            None
        }
        None => check_rows_property(root.get(policy.rows_property()), &source, &mut collect).ok().flatten(),
    };
    let requirements = matches!(kind, ListKind::Builtin).then(|| root.get(REQUIREMENTS_KEY)).flatten();
    let template = root.get(TEMPLATE_KEY);
    let _ = check_declarations(template, root.get(STATE_KEY), requirements, &source, &policy, &mut collect);
    let template_names = template.and_then(Value::as_object).is_some_and(|template| template.contains_key("name"));
    for (index, row) in rows.into_iter().flatten().enumerate() {
        let _ = check_row(index, row, &source, &policy, template_names, &mut collect);
    }
    findings
}

/// The finding for a host list kind whose rows are written under the
/// built-in `list:` key instead of the kind's own rows property: located
/// at `/list`, reason [`ListReason::WrongRowsKey`], advising both valid
/// edits (rename the key, or declare `kind: list` for a data list).
/// `None` when the kind's rows property is written, no `list:` is, or
/// `kind` is the built-in list. Claudine's retired `kind: sequence` +
/// `list:` form is this shape; its routes share this check.
#[must_use]
pub fn misplaced_rows_key(root: &Map<String, Value>, path: &Path, kind: &ListKind) -> Option<ListError> {
    let ListKind::Registered(policy) = kind else { return None };
    let rows_key = policy.rows_property();
    if rows_key == BUILTIN_ROWS_PROPERTY || root.contains_key(rows_key) || !root.contains_key(BUILTIN_ROWS_PROPERTY) {
        return None;
    }
    let source = ListSource::new(path, "", rows_key);
    let owner = root
        .get("kind")
        .and_then(Value::as_str)
        .map_or_else(|| "this list kind".to_string(), |name| format!("`kind: {name}`"));
    let message = format!(
        "`{BUILTIN_ROWS_PROPERTY}:` holds the rows of a `kind: list` data list; {owner} keeps its rows under \
         `{rows_key}:`. Rename `{BUILTIN_ROWS_PROPERTY}:` to `{rows_key}:`, or set `kind: list` when the file is a \
         data list whose root a `kind: list` admits"
    );
    Some(
        source
            .error(ListErrorCode::InvalidRoot, source.declaration(BUILTIN_ROWS_PROPERTY), message)
            .with_key(BUILTIN_ROWS_PROPERTY)
            .with_suggestion(rows_key)
            .with_reason(ListReason::WrongRowsKey),
    )
}

/// A reporter: the live path returns the first failure (`&mut Err`), the
/// passive path records it and continues.
type Report<'r> = dyn FnMut(ListError) -> Result<(), ListError> + 'r;

fn check_builtin_root(root: &Map<String, Value>, source: &ListSource, report: &mut Report<'_>) -> Result<(), ListError> {
    for key in root.keys().filter(|key| !BUILTIN_ROOT_KEYS.contains(&key.as_str())) {
        report(
            source
                .error(ListErrorCode::InvalidRoot, source.declaration(key), format!("`{key}` is not a `kind: list` root key"))
                .with_key(key.clone())
                .with_reason(ListReason::UnknownKey),
        )?;
    }
    Ok(())
}

/// The rows array, judged present and an array.
fn check_rows_property<'v>(
    rows: Option<&'v Value>,
    source: &ListSource,
    report: &mut Report<'_>,
) -> Result<Option<&'v Vec<Value>>, ListError> {
    let key = source.rows_key().to_string();
    let refuse = |reason: ListReason, message: String| {
        source.error(ListErrorCode::InvalidRoot, source.rows(), message).with_key(key.clone()).with_reason(reason)
    };
    match rows {
        Some(Value::Array(rows)) => Ok(Some(rows)),
        None => report(refuse(ListReason::Missing, format!("the list's rows are missing; write `{key}:` as an array"))).map(|()| None),
        Some(Value::Null) => report(refuse(ListReason::Null, format!("`{key}` must be an array of rows, not null"))).map(|()| None),
        Some(other) => report(refuse(
            ListReason::WrongType,
            format!("`{key}` must be an array of rows, got {}", type_name(other)),
        ))
        .map(|()| None),
    }
}

/// The template, `$state`, and requirement declarations; returns the
/// template when it is a mapping.
fn check_declarations(
    template: Option<&Value>,
    state: Option<&Value>,
    requirements: Option<&Value>,
    source: &ListSource,
    policy: &RowKeyPolicy,
    report: &mut Report<'_>,
) -> Result<Option<Map<String, Value>>, ListError> {
    let template = match template {
        None => None,
        Some(value) => check_template(value, source, policy, report)?,
    };
    if let Some(state) = state {
        check_schema_carrier(state, STATE_KEY, true, source, report)?;
    }
    if let Some(requirements) = requirements {
        check_schema_carrier(requirements, REQUIREMENTS_KEY, false, source, report)?;
    }
    Ok(template)
}

fn check_template(
    value: &Value,
    source: &ListSource,
    policy: &RowKeyPolicy,
    report: &mut Report<'_>,
) -> Result<Option<Map<String, Value>>, ListError> {
    let declaration = |reason: ListReason, message: String| {
        source
            .error(ListErrorCode::InvalidDeclaration, source.declaration(TEMPLATE_KEY), message)
            .with_key(TEMPLATE_KEY)
            .with_reason(reason)
    };
    let template = match value {
        Value::Object(template) => template,
        Value::Null => {
            report(declaration(ListReason::Null, "`template` must not be null; remove the key to declare no defaults".into()))?;
            return Ok(None);
        }
        other => {
            report(declaration(ListReason::WrongType, format!("`template` must be a mapping, got {}", type_name(other))))?;
            return Ok(None);
        }
    };
    for (key, default) in template {
        let at = source.template_field(key);
        if let Some(reason) = policy.template_key_refusal(key) {
            report(
                source
                    .error(ListErrorCode::ReservedField, at.clone(), format!("a template may not supply `{key}`: {}", reserved_phrase(reason)))
                    .with_key(key.clone())
                    .with_reason(reason),
            )?;
            continue;
        }
        let Value::String(text) = default else { continue };
        if crate::markdown::compose::value_origin::authored_shell_candidate(text) {
            report(
                source
                    .error(
                        ListErrorCode::TemplateShell,
                        at,
                        format!("the template default for `{key}` is shell expansion, which a list never runs"),
                    )
                    .with_key(key.clone())
                    .with_reason(ListReason::Invalid),
            )?;
            continue;
        }
        if let Err(error) = prepare_value(default, AuthoredMode::InterpolatedValue) {
            report(
                source
                    .error(ListErrorCode::InvalidDeclaration, at, format!("the template default for `{key}` does not parse: {error}"))
                    .with_key(key.clone())
                    .with_reason(ListReason::Invalid)
                    .with_cause(error),
            )?;
        }
    }
    Ok(Some(template.clone()))
}

/// A schema declaration's authored shape: an inline mapping (`{}` is
/// open), a nonblank reference, or (where `unions` allows) a nonempty root
/// union of mappings and nonblank references; and each mapping or
/// reference (the carrier, or each arm) as the shared schema parser reads
/// it, reported at the field it rejects. A failure is reported once, at the
/// most specific place: a wrong-shaped arm at that arm, a malformed field
/// at that field. What a reference names, and whether it is an object
/// schema, is judged when it is prepared.
fn check_schema_carrier(
    value: &Value,
    key: &str,
    unions: bool,
    source: &ListSource,
    report: &mut Report<'_>,
) -> Result<(), ListError> {
    let declaration = |property: String, reason: ListReason, message: String| {
        source.error(ListErrorCode::InvalidDeclaration, property, message).with_key(key.to_string()).with_reason(reason)
    };
    let at = source.declaration(key);
    let expected = if unions {
        "a schema mapping, a schema file reference, or a root union of them"
    } else {
        "a schema mapping or a schema file reference"
    };
    let definition = |unit: &Value, at: &str| -> Option<ListError> {
        let (segments, error) = super::site::definition_failure(unit)?;
        let property = segments.iter().fold(at.to_string(), |pointer, segment| format!("{pointer}/{}", pointer_token(segment)));
        let message = format!("`{key}` is not a valid schema declaration: {error}");
        Some(declaration(property, ListReason::Invalid, message).with_cause(error))
    };
    match value {
        Value::Object(_) => definition(value, &at).map_or(Ok(()), &mut *report),
        Value::String(text) if text.trim().is_empty() => {
            report(declaration(at, ListReason::Blank, format!("`{key}` must not be a blank reference")))
        }
        Value::String(_) => definition(value, &at).map_or(Ok(()), &mut *report),
        Value::Null => report(declaration(at, ListReason::Null, format!("`{key}` must not be null; remove the key to declare none"))),
        Value::Array(arms) if unions && arms.is_empty() => {
            report(declaration(at, ListReason::Missing, format!("a `{key}` root union needs at least one arm")))
        }
        Value::Array(arms) if unions => {
            for (index, arm) in arms.iter().enumerate() {
                let arm_at = format!("{at}/{index}");
                let reason = match arm {
                    Value::Object(_) => {
                        definition(arm, &arm_at).map_or(Ok(()), &mut *report)?;
                        continue;
                    }
                    Value::String(text) if !text.trim().is_empty() => {
                        definition(arm, &arm_at).map_or(Ok(()), &mut *report)?;
                        continue;
                    }
                    Value::String(_) => ListReason::Blank,
                    Value::Null => ListReason::Null,
                    _ => ListReason::WrongType,
                };
                report(declaration(
                    arm_at,
                    reason,
                    format!("a `{key}` union arm must be a schema mapping or a nonblank reference, got {}", type_name(arm)),
                ))?;
            }
            Ok(())
        }
        other => report(declaration(at, ListReason::WrongType, format!("`{key}` must be {expected}, got {}", type_name(other)))),
    }
}

/// One authored row's shape, its row-authored keys, and its authored name.
/// A missing name is judged only when `template_names` is false; the
/// renderer judges a missing name after the template fills.
pub(crate) fn check_row(
    index: usize,
    row: &Value,
    source: &ListSource,
    policy: &RowKeyPolicy,
    template_names: bool,
    report: &mut Report<'_>,
) -> Result<(), ListError> {
    let at_row = |code: ListErrorCode, property: String, message: String| {
        source.error(code, property, message).with_row(index + 1)
    };
    match row {
        Value::String(name) if name.trim().is_empty() => report(
            at_row(ListErrorCode::InvalidName, source.row(index), format!("row {} has a blank name", index + 1))
                .with_key("name")
                .with_reason(ListReason::Blank),
        ),
        Value::String(_) => Ok(()),
        Value::Object(map) => {
            for key in map.keys() {
                if let Some(reason) = policy.row_key_refusal(key) {
                    report(
                        at_row(
                            ListErrorCode::ReservedField,
                            source.row_field(index, key),
                            format!("row {} may not author `{key}`: {}", index + 1, reserved_phrase(reason)),
                        )
                        .with_key(key.clone())
                        .with_reason(reason),
                    )?;
                }
            }
            match map.get("name") {
                Some(name) => check_name(name, source.row_field(index, "name"), index, source, report),
                None if template_names => Ok(()),
                None => report(
                    at_row(
                        ListErrorCode::InvalidName,
                        source.row_field(index, "name"),
                        format!("row {} has no `name`, and no template default supplies one", index + 1),
                    )
                    .with_key("name")
                    .with_reason(ListReason::Missing),
                ),
            }
        }
        other => report(
            at_row(
                ListErrorCode::InvalidRow,
                source.row(index),
                format!("row {} must be a name or a mapping, got {}", index + 1, type_name(other)),
            )
            .with_reason(if other.is_null() { ListReason::Null } else { ListReason::WrongType }),
        ),
    }
}

/// A row name's value, located at `property`: a nonblank string.
pub(crate) fn check_name(
    name: &Value,
    property: String,
    index: usize,
    source: &ListSource,
    report: &mut Report<'_>,
) -> Result<(), ListError> {
    let refuse = |reason: ListReason, message: String| {
        source.error(ListErrorCode::InvalidName, property.clone(), message).with_row(index + 1).with_key("name").with_reason(reason)
    };
    match name {
        Value::String(text) if text.trim().is_empty() => report(refuse(ListReason::Blank, format!("row {} has a blank name", index + 1))),
        Value::String(_) => Ok(()),
        Value::Null => report(refuse(ListReason::Null, format!("row {}'s `name` must be a string, not null", index + 1))),
        other => report(refuse(
            ListReason::WrongType,
            format!("row {}'s `name` must be a string, got {}", index + 1, type_name(other)),
        )),
    }
}

fn reserved_phrase(reason: ListReason) -> &'static str {
    match reason {
        ListReason::Generated => "it is generated for every row",
        _ => "the list kind reserves it",
    }
}

/// A value's JSON type name, as list messages spell it.
pub(crate) fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "a mapping",
    }
}
