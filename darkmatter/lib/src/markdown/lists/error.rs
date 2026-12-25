//! The `dm.list.*` error catalog: every code a list failure reports, the
//! typed detail fields each code declares, and [`ListError`], the one
//! typed failure every consumer projects (composition reporting, a
//! lifecycle `failure` event's `err.*`, Claudine, and the editor).
//!
//! A code's detail is closed and always complete: every field the code
//! declares is present in [`ListError::detail`], an unavailable one as
//! `null`, so a handler can read `err.detail.row` without first testing
//! whether the key exists.

use std::error::Error as StdError;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::lifecycle::envelope::{DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION, DiagnosticSnapshot, concise_message};

/// The coarse domain every list code belongs to: its dotted prefix.
pub const LIST_CATEGORY: &str = "dm.list";

/// The type of one detail field, as an `err.detail` reader sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListDetailType {
    /// A file path, written as a string.
    File,
    /// A string.
    String,
    /// A number.
    Number,
    /// A list of file paths.
    FileList,
}

impl ListDetailType {
    /// The type's SimplifiedSchema spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::String => "string",
            Self::Number => "number",
            Self::FileList => "file[]",
        }
    }
}

/// One declared detail field: its name and type.
pub type ListDetailField = (&'static str, ListDetailType);

const SOURCE: ListDetailField = ("source", ListDetailType::File);
const PROPERTY: ListDetailField = ("property", ListDetailType::String);
const ROW: ListDetailField = ("row", ListDetailType::Number);
const ID: ListDetailField = ("id", ListDetailType::String);
const KEY: ListDetailField = ("key", ListDetailType::String);
const REASON: ListDetailField = ("reason", ListDetailType::String);
const DOCUMENT: ListDetailField = ("document", ListDetailType::File);
const TRAIL: ListDetailField = ("trail", ListDetailType::FileList);
const LIMIT: ListDetailField = ("limit", ListDetailType::Number);

/// What kind of list failure happened: one registered `dm.list.*` code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ListErrorCode {
    /// An unknown root key, or a missing, null, or wrong-shaped rows
    /// property.
    InvalidRoot,
    /// A malformed template or schema declaration, or a schema reference
    /// that does not resolve.
    InvalidDeclaration,
    /// A row of the wrong type.
    InvalidRow,
    /// A missing, blank, or non-string row name.
    InvalidName,
    /// A reserved key authored in a row or a template.
    ReservedField,
    /// A caller input that does not satisfy the list's `$schema`.
    Requirement,
    /// A finished row that does not satisfy `$state`, including an
    /// execution-only requirement on a data read.
    State,
    /// Authored shell expansion in a string template.
    TemplateShell,
    /// A template expression that failed to evaluate. The producer retains
    /// the typed expression failure as its cause.
    TemplateExpression,
    /// A list that reads itself, directly or through other lists.
    Cycle,
    /// A chain of nested list reads deeper than the nesting limit.
    Depth,
}

impl ListErrorCode {
    /// Every code, in catalog order.
    pub const ALL: [Self; 11] = [
        Self::InvalidRoot,
        Self::InvalidDeclaration,
        Self::InvalidRow,
        Self::InvalidName,
        Self::ReservedField,
        Self::Requirement,
        Self::State,
        Self::TemplateShell,
        Self::TemplateExpression,
        Self::Cycle,
        Self::Depth,
    ];

    /// The stable dotted code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRoot => "dm.list.invalid_root",
            Self::InvalidDeclaration => "dm.list.invalid_declaration",
            Self::InvalidRow => "dm.list.invalid_row",
            Self::InvalidName => "dm.list.invalid_name",
            Self::ReservedField => "dm.list.reserved_field",
            Self::Requirement => "dm.list.requirement",
            Self::State => "dm.list.state",
            Self::TemplateShell => "dm.list.template_shell",
            Self::TemplateExpression => "dm.list.template_expression",
            Self::Cycle => "dm.list.cycle",
            Self::Depth => "dm.list.depth",
        }
    }

    /// The code `code` names, when it is a list code.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|candidate| candidate.as_str() == code)
    }

    /// What the code identifies, for catalogs and help text.
    #[must_use]
    pub const fn summary(self) -> &'static str {
        match self {
            Self::InvalidRoot => "a list root with an unknown key, or a missing, null, or wrong-shaped rows property",
            Self::InvalidDeclaration => "a malformed list template or schema declaration, or an unresolved schema reference",
            Self::InvalidRow => "a list row of the wrong type",
            Self::InvalidName => "a list row with a missing, blank, or non-string name",
            Self::ReservedField => "a reserved key authored in a list row or template",
            Self::Requirement => "a caller input that does not satisfy a list's requirements",
            Self::State => "a finished list row that does not satisfy `$state`",
            Self::TemplateShell => "authored shell expansion in a list template",
            Self::TemplateExpression => "a list template expression that failed",
            Self::Cycle => "a list that reads itself through `load_data`",
            Self::Depth => "a chain of nested list reads deeper than the nesting limit",
        }
    }

    /// The detail fields the code declares, in projection order. Every
    /// code declares `source` and `property`.
    #[must_use]
    pub const fn detail(self) -> &'static [ListDetailField] {
        match self {
            Self::InvalidRoot | Self::InvalidDeclaration | Self::TemplateShell => &[SOURCE, PROPERTY, KEY, REASON],
            Self::InvalidRow
            | Self::InvalidName
            | Self::ReservedField
            | Self::State
            | Self::TemplateExpression => &[SOURCE, PROPERTY, ROW, ID, KEY, REASON],
            Self::Requirement => &[SOURCE, PROPERTY, DOCUMENT, KEY, REASON],
            Self::Cycle => &[SOURCE, PROPERTY, KEY, TRAIL],
            Self::Depth => &[SOURCE, PROPERTY, KEY, TRAIL, LIMIT],
        }
    }
}

impl fmt::Display for ListErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Every `dm.list.*` code with what it identifies.
pub const LIST_DIAGNOSTIC_CODES: [(&str, &str); 11] = {
    let mut codes = [("", ""); 11];
    let mut index = 0;
    while index < ListErrorCode::ALL.len() {
        let code = ListErrorCode::ALL[index];
        codes[index] = (code.as_str(), code.summary());
        index += 1;
    }
    codes
};

/// Why a field or shape was refused: the `reason` detail of a list error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListReason {
    /// A required value is not written.
    Missing,
    /// A value is written as `null` where `null` is not allowed.
    Null,
    /// A value has the wrong type.
    WrongType,
    /// A string is empty or only whitespace.
    Blank,
    /// A key the closed shape does not declare.
    UnknownKey,
    /// A key the host or the list kind reserves.
    Reserved,
    /// A key Darkmatter generates for every row (`id`, `index`, …).
    Generated,
    /// A `$state` requirement on a value only a runner supplies.
    ExecutionOnly,
    /// A reference that does not resolve.
    Unresolved,
    /// A value a schema refused.
    Invalid,
    /// A host list's rows written under the built-in `list:` key instead
    /// of the kind's own rows property.
    WrongRowsKey,
}

impl ListReason {
    /// The reason as `err.detail.reason` reads it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Null => "null",
            Self::WrongType => "wrong_type",
            Self::Blank => "blank",
            Self::UnknownKey => "unknown_key",
            Self::Reserved => "reserved",
            Self::Generated => "generated",
            Self::ExecutionOnly => "execution_only",
            Self::Unresolved => "unresolved",
            Self::Invalid => "invalid",
            Self::WrongRowsKey => "wrong_rows_key",
        }
    }
}

/// A typed list failure: its code, where in the list it is, and the typed
/// cause beneath it (a schema or expression failure), when one exists.
///
/// The builder methods set the facts a failure knows; [`Self::detail`]
/// projects exactly the fields [`ListErrorCode::detail`] declares.
#[derive(Debug, Clone)]
pub struct ListError {
    /// Boxed: a list error travels in many `Result`s, which stay small.
    inner: Box<Fields>,
}

#[derive(Debug, Clone)]
struct Fields {
    code: ListErrorCode,
    message: String,
    source_file: Option<PathBuf>,
    property: String,
    row: Option<usize>,
    id: Option<String>,
    key: Option<String>,
    suggestion: Option<String>,
    validator_refusal: Option<crate::user_events::document_schema::ValidatorRefusal>,
    reason: Option<ListReason>,
    document: Option<PathBuf>,
    trail: Vec<PathBuf>,
    limit: Option<usize>,
    position: Option<(usize, usize)>,
    reference: Option<(PathBuf, String)>,
    cause: Option<Arc<dyn StdError + Send + Sync>>,
    event: crate::user_events::catalog::EventAttachment,
}

#[allow(missing_docs)]
impl ListError {
    /// A `code` failure described by `message`, at the list root (`""`).
    pub fn new(code: ListErrorCode, message: impl Into<String>) -> Self {
        Self { inner: Box::new(Fields {
            code,
            message: message.into(),
            source_file: None,
            property: String::new(),
            row: None,
            id: None,
            key: None,
            suggestion: None,
            validator_refusal: None,
            reason: None,
            document: None,
            trail: Vec::new(),
            limit: None,
            position: None,
            reference: None,
            cause: None,
            event: Default::default(),
        }) }
    }

    pub(crate) fn event(&self) -> &crate::user_events::catalog::EventAttachment {
        &self.inner.event
    }

    /// The file that declares the list.
    #[must_use]
    pub fn with_source(mut self, source: impl Into<PathBuf>) -> Self {
        self.inner.source_file = Some(source.into());
        self
    }

    /// The RFC 6901 pointer of the authored property in the list source.
    #[must_use]
    pub fn at(mut self, property: impl Into<String>) -> Self {
        self.inner.property = property.into();
        self
    }

    /// The one-based authored row number.
    #[must_use]
    pub fn with_row(mut self, row: usize) -> Self {
        self.inner.row = Some(row);
        self
    }

    /// The row's generated ID, once allocated.
    #[must_use]
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.inner.id = Some(id.into());
        self
    }

    #[must_use]
    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.inner.key = Some(key.into());
        self
    }

    /// The key the author meant: the rows property a registered list kind
    /// keeps its rows under, for a [`ListReason::WrongRowsKey`].
    #[must_use]
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.inner.suggestion = Some(suggestion.into());
        self
    }

    /// The JSON Schema validator's own words for a requirement or `$state`
    /// refusal, quoted by the event.
    #[must_use]
    pub fn with_validator_message(self, message: impl Into<String>) -> Self {
        self.with_validator_refusal(crate::user_events::document_schema::ValidatorRefusal::Words(message.into()))
    }

    /// What the validator said about a requirement or `$state` refusal, as
    /// the event sends it.
    #[must_use]
    pub fn with_validator_refusal(mut self, refusal: crate::user_events::document_schema::ValidatorRefusal) -> Self {
        self.inner.validator_refusal = Some(refusal);
        self
    }

    #[must_use]
    pub fn with_reason(mut self, reason: ListReason) -> Self {
        self.inner.reason = Some(reason);
        self
    }

    /// The calling document whose values a requirement judged.
    #[must_use]
    pub fn with_document(mut self, document: impl Into<PathBuf>) -> Self {
        self.inner.document = Some(document.into());
        self
    }

    /// The resolved list sources from the outermost read to the attempted
    /// one.
    #[must_use]
    pub fn with_trail(mut self, trail: Vec<PathBuf>) -> Self {
        self.inner.trail = trail;
        self
    }

    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.inner.limit = Some(limit);
        self
    }

    /// The 1-based line and character column of [`Self::property`] in
    /// [`Self::source_file`], when the layer that raised the failure proved
    /// it in the text it read. Without one, a projection that holds the
    /// list's own text locates the pointer there.
    #[must_use]
    pub fn with_position(mut self, line: usize, column: usize) -> Self {
        self.inner.position = Some((line, column));
        self
    }

    /// The list's own declaration that names the file the failure is in:
    /// the list file and the pointer of the reference (`/$state`, or a
    /// union arm such as `/$state/1`). Set only when [`Self::source_file`]
    /// is that referenced file.
    #[must_use]
    pub fn with_reference(mut self, file: impl Into<PathBuf>, pointer: impl Into<String>) -> Self {
        self.inner.reference = Some((file.into(), pointer.into()));
        self
    }

    /// The typed failure beneath this one (a schema or expression error).
    #[must_use]
    pub fn with_cause(mut self, cause: impl StdError + Send + Sync + 'static) -> Self {
        self.inner.cause = Some(Arc::new(cause));
        self
    }

    #[must_use]
    pub fn code(&self) -> ListErrorCode {
        self.inner.code
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.inner.message
    }

    #[must_use]
    pub fn source_file(&self) -> Option<&Path> {
        self.inner.source_file.as_deref()
    }

    #[must_use]
    pub fn property(&self) -> &str {
        &self.inner.property
    }

    #[must_use]
    pub fn row(&self) -> Option<usize> {
        self.inner.row
    }

    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.inner.id.as_deref()
    }

    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.inner.key.as_deref()
    }

    #[must_use]
    pub fn suggestion(&self) -> Option<&str> {
        self.inner.suggestion.as_deref()
    }

    #[must_use]
    pub fn validator_refusal(&self) -> Option<&crate::user_events::document_schema::ValidatorRefusal> {
        self.inner.validator_refusal.as_ref()
    }

    #[must_use]
    pub fn reason(&self) -> Option<ListReason> {
        self.inner.reason
    }

    #[must_use]
    pub fn document(&self) -> Option<&Path> {
        self.inner.document.as_deref()
    }

    #[must_use]
    pub fn trail(&self) -> &[PathBuf] {
        &self.inner.trail
    }

    #[must_use]
    pub fn limit(&self) -> Option<usize> {
        self.inner.limit
    }

    /// See [`Self::with_position`].
    #[must_use]
    pub fn position(&self) -> Option<(usize, usize)> {
        self.inner.position
    }

    /// See [`Self::with_reference`].
    #[must_use]
    pub fn reference(&self) -> Option<(&Path, &str)> {
        self.inner.reference.as_ref().map(|(file, pointer)| (file.as_path(), pointer.as_str()))
    }

    /// Whether `try` may recover from this failure: a row of the wrong
    /// shape, a bad row name, a reserved key a row authored, or a finished
    /// row's state. A reserved template key, and every declaration, root,
    /// requirement, template, and recursion failure, propagates.
    #[must_use]
    pub fn is_recoverable(&self) -> bool {
        match self.inner.code {
            ListErrorCode::InvalidRow | ListErrorCode::InvalidName | ListErrorCode::State => true,
            ListErrorCode::ReservedField => self.inner.row.is_some(),
            _ => false,
        }
    }

    /// The code's declared detail: every field present, an unavailable one
    /// `null`.
    #[must_use]
    pub fn detail(&self) -> Value {
        let path = |path: &Path| Value::String(path.to_string_lossy().into_owned());
        let mut detail = Map::new();
        for (name, _) in self.inner.code.detail() {
            let value = match *name {
                "source" => self.inner.source_file.as_deref().map_or(Value::Null, path),
                "property" => Value::String(self.inner.property.clone()),
                "row" => self.inner.row.map_or(Value::Null, Value::from),
                "id" => self.inner.id.clone().map_or(Value::Null, Value::String),
                "key" => self.inner.key.clone().map_or(Value::Null, Value::String),
                "reason" => self.inner.reason.map_or(Value::Null, |reason| Value::from(reason.as_str())),
                "document" => self.inner.document.as_deref().map_or(Value::Null, path),
                "trail" => Value::Array(self.inner.trail.iter().map(|file| path(file)).collect()),
                "limit" => self.inner.limit.map_or(Value::Null, Value::from),
                other => unreachable!("`{other}` is not a list detail field"),
            };
            detail.insert((*name).to_string(), value);
        }
        Value::Object(detail)
    }

    /// The lifecycle projection of this failure: what a `failure` event
    /// reads as `err.*`.
    #[must_use]
    pub fn snapshot(&self) -> DiagnosticSnapshot {
        DiagnosticSnapshot {
            schema_version: DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION,
            category: LIST_CATEGORY.to_string(),
            code: self.inner.code.as_str().to_string(),
            disposition: "correctable".to_string(),
            origin: "author".to_string(),
            severity: "error".to_string(),
            detail: self.detail(),
            message: concise_message(&self.to_string()),
            cause: None,
            frontmatter_excerpt: None,
        }
    }

    /// The snapshot of a bare `code` with `message` and no typed source:
    /// every declared detail field `null`, `property` the root pointer.
    #[must_use]
    pub fn snapshot_for_code(code: ListErrorCode, message: String) -> DiagnosticSnapshot {
        let mut snapshot = Self::new(code, String::new()).snapshot();
        snapshot.detail = Value::Object(
            code.detail().iter().map(|(name, _)| ((*name).to_string(), Value::Null)).collect(),
        );
        snapshot.message = concise_message(&message);
        snapshot
    }

    /// The first [`ListError`] in `error`'s source chain, `error` included,
    /// including one an expression failure carries
    /// ([`ExpressionError::List`](crate::markdown::compose::expression::ExpressionError::List)).
    #[must_use]
    pub fn find_in<'e>(error: &'e (dyn StdError + 'static)) -> Option<&'e Self> {
        use crate::markdown::compose::expression::ExpressionError;
        let mut current = Some(error);
        while let Some(error) = current {
            if let Some(found) = error.downcast_ref::<Self>() {
                return Some(found);
            }
            let expression = error
                .downcast_ref::<ExpressionError>()
                .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref));
            if let Some(list) = expression.and_then(ExpressionError::list_failure) {
                return Some(&list.error);
            }
            current = error.source();
        }
        None
    }
}

impl fmt::Display for ListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.inner.message)?;
        if let Some(source) = &self.inner.source_file {
            write!(f, " ({}", source.display())?;
            if !self.inner.property.is_empty() {
                write!(f, " at `{}`", self.inner.property)?;
            }
            if let Some((file, pointer)) = &self.inner.reference {
                write!(f, ", named by `{pointer}` in {}", file.display())?;
            }
            f.write_str(")")?;
        }
        Ok(())
    }
}

impl StdError for ListError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.inner.cause.as_deref().map(|cause| cause as &(dyn StdError + 'static))
    }
}

/// Two list errors are equal when they report the same failure; a typed
/// cause is compared by its rendering.
impl PartialEq for ListError {
    fn eq(&self, other: &Self) -> bool {
        self.inner.code == other.inner.code
            && self.inner.message == other.inner.message
            && self.inner.source_file == other.inner.source_file
            && self.inner.property == other.inner.property
            && self.inner.row == other.inner.row
            && self.inner.id == other.inner.id
            && self.inner.key == other.inner.key
            && self.inner.reason == other.inner.reason
            && self.inner.document == other.inner.document
            && self.inner.trail == other.inner.trail
            && self.inner.limit == other.inner.limit
            && self.inner.position == other.inner.position
            && self.inner.reference == other.inner.reference
            && self.inner.cause.as_ref().map(ToString::to_string) == other.inner.cause.as_ref().map(ToString::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_listed_once_under_the_list_category() {
        let mut codes: Vec<&str> = ListErrorCode::ALL.iter().map(|code| code.as_str()).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), ListErrorCode::ALL.len());
        for code in ListErrorCode::ALL {
            assert_eq!(code.as_str().rsplit_once('.').map(|(prefix, _)| prefix), Some(LIST_CATEGORY));
            assert_eq!(ListErrorCode::from_code(code.as_str()), Some(code));
        }
        assert_eq!(ListErrorCode::from_code("dm.list.unknown"), None);
        assert_eq!(
            LIST_DIAGNOSTIC_CODES.map(|(code, _)| code).to_vec(),
            ListErrorCode::ALL.map(ListErrorCode::as_str).to_vec()
        );
    }

    #[test]
    fn a_cause_stays_reachable_through_the_chain() {
        let cause = std::io::Error::other("the import is missing");
        let error = ListError::new(ListErrorCode::InvalidDeclaration, "`$state` does not resolve").with_cause(cause);
        assert_eq!(error.source().map(ToString::to_string).as_deref(), Some("the import is missing"));
    }
}
