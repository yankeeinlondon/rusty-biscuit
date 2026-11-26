//! Shared machinery for the documents introduced with R2 storage.
//!
//! Every such document is a JSON object whose `kind` and `schema_version` are
//! read before anything else, so a document from another generation is
//! refused as incompatible rather than reported as a pile of field problems.
//! Its fields are then read strictly: unknown fields are refused, an
//! explicit `null` is never read as absence, and no load-bearing field has a
//! default. A later document implements [`Document`] and reads its body with
//! [`Fields`] and the value readers below.

use std::fmt;

use crate::canonical::python::repr;
use crate::canonical::{
    Json, Object, Problem, canonical, child_pointer, identity, index_pointer, load_strict,
};
use crate::error::EvidenceError;

use super::generation;
use super::original::{is_git_sha, is_identity, is_sha256};

/// The bound on a canonical cell-record revision.
pub const RECORD_SIZE_LIMIT: usize = 256 * 1024;
/// The bound on every other new control document.
pub const CONTROL_DOCUMENT_LIMIT: usize = 1024 * 1024;

/// Why a new-generation document was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentError {
    /// `schema_version` names a generation this client does not read; no
    /// other field was read.
    Incompatible {
        kind: String,
        found: String,
        supported: u32,
    },
    /// Every located problem found.
    Invalid(Vec<Problem>),
}

impl DocumentError {
    pub(crate) fn one(code: &str, pointer: &str, detail: impl fmt::Display) -> Self {
        Self::Invalid(vec![problem(code, pointer, detail)])
    }

    /// The located problems (empty for an incompatible version).
    pub fn problems(&self) -> &[Problem] {
        match self {
            Self::Incompatible { .. } => &[],
            Self::Invalid(problems) => problems,
        }
    }

    /// The client error for a document submitted as input, naming `source`
    /// (a file or object key) in the message.
    pub fn into_input_error(self, source: &str) -> EvidenceError {
        match self {
            Self::Incompatible {
                kind,
                found,
                supported,
            } => EvidenceError::IncompatibleVersion {
                kind,
                found,
                supported: supported.to_string(),
            },
            Self::Invalid(problems) => {
                EvidenceError::InvalidInput(format!("{source}: {}", joined(&problems)))
            }
        }
    }

    /// The client error for a stored object at `key` that does not validate.
    pub fn into_stored_error(self, key: &str) -> EvidenceError {
        match self {
            Self::Incompatible {
                kind,
                found,
                supported,
            } => EvidenceError::IncompatibleVersion {
                kind,
                found,
                supported: supported.to_string(),
            },
            Self::Invalid(problems) => EvidenceError::Malformed {
                key: key.to_owned(),
                reason: joined(&problems),
            },
        }
    }
}

fn joined(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(Problem::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Incompatible {
                kind,
                found,
                supported,
            } => {
                write!(
                    formatter,
                    "incompatible {kind} version {found}; this client reads {supported}"
                )
            }
            Self::Invalid(problems) => formatter.write_str(&joined(problems)),
        }
    }
}

impl std::error::Error for DocumentError {}

impl From<DocumentError> for EvidenceError {
    fn from(error: DocumentError) -> Self {
        error.into_input_error("document")
    }
}

/// A problem whose message begins with its code, as the original
/// validators' do.
pub(crate) fn problem(code: &str, pointer: &str, detail: impl fmt::Display) -> Problem {
    let place = if pointer.is_empty() {
        "the document"
    } else {
        pointer
    };
    Problem::new(code, pointer, format!("{code}: {place} {detail}"))
}

/// A versioned document introduced with R2 storage.
///
/// Implementations read and write only their body; `kind` and
/// `schema_version` are handled here, and the supported version comes from
/// [`generation`], so the generation table stays the one place a version is
/// written down.
pub trait Document: Sized {
    /// The `kind` member, as listed in [`super::INTRODUCED`].
    const KIND: &'static str;
    /// The largest canonical form, and the largest input loaded.
    const MAX_BYTES: usize;
    /// Whether this contract also reads its frozen version 1.
    const READS_V1: bool = false;
    /// Earlier generations after version 1 this contract still reads.
    const READS_EARLIER: &'static [u32] = &[];

    /// The wire generation of this value.
    fn schema_version(&self) -> u32 {
        supported(Self::KIND)
    }

    /// Reads the body. Returns `None` once a problem has been recorded.
    fn read(fields: &mut Fields<'_>) -> Option<Self>;

    /// The body members, without `kind` and `schema_version`.
    fn body(&self) -> Object;

    /// Cross-field invariants, checked on load and before writing.
    fn invariants(&self) -> Vec<Problem> {
        Vec::new()
    }

    /// Loads and validates `bytes` (at most [`Self::MAX_BYTES`]).
    ///
    /// # Errors
    ///
    /// A loader problem, an incompatible version, or every field problem.
    fn load(bytes: &[u8]) -> Result<Self, DocumentError> {
        let value = load_strict(bytes, Self::MAX_BYTES)
            .map_err(|found| DocumentError::Invalid(vec![found]))?;
        Self::from_value(&value)
    }

    /// Validates an already loaded document.
    ///
    /// # Errors
    ///
    /// As [`Self::load`], without the loader's problems.
    fn from_value(value: &Json) -> Result<Self, DocumentError> {
        let mut fields = read_header(value, Self::KIND, "", Self::READS_V1, Self::READS_EARLIER)?;
        let document = Self::read(&mut fields);
        let wire_version = fields.schema_version();
        fields.finish()?;
        let document = document.ok_or_else(|| DocumentError::Invalid(Vec::new()))?;
        if wire_version != Some(u64::from(document.schema_version())) {
            return Err(DocumentError::one(
                "integrity",
                "/revision",
                "does not match this document's schema version",
            ));
        }
        let problems = document.invariants();
        if problems.is_empty() {
            Ok(document)
        } else {
            Err(DocumentError::Invalid(problems))
        }
    }

    /// The whole document, `kind` and `schema_version` included.
    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object.insert("kind", Self::KIND).insert(
            "schema_version",
            Json::uint(u64::from(self.schema_version())),
        );
        for (key, value) in self.body().iter() {
            object.insert(&key.to_string_lossy(), value.clone());
        }
        Json::Object(object)
    }

    /// Canonical text, after re-checking the invariants and the size bound.
    ///
    /// # Errors
    ///
    /// An invariant problem, or `document-too-large` past [`Self::MAX_BYTES`].
    /// An oversized document is an error, never split.
    fn to_canonical(&self) -> Result<String, DocumentError> {
        let problems = self.invariants();
        if !problems.is_empty() {
            return Err(DocumentError::Invalid(problems));
        }
        let text = canonical(&self.to_json());
        if text.len() > Self::MAX_BYTES {
            return Err(DocumentError::one(
                "document-too-large",
                "",
                format_args!(
                    "is {} canonical bytes, over the {}-byte limit for a {}",
                    text.len(),
                    Self::MAX_BYTES,
                    Self::KIND
                ),
            ));
        }
        Ok(text)
    }

    /// SHA-256 of the canonical text, with its byte length.
    ///
    /// # Errors
    ///
    /// As [`Self::to_canonical`].
    fn digest(&self) -> Result<(String, usize), DocumentError> {
        let text = self.to_canonical()?;
        Ok((identity(&text), text.len()))
    }
}

fn supported(kind: &str) -> u32 {
    generation(kind).map_or(0, |generation| generation.version)
}

/// Reads `kind`, then `schema_version`, of the document object at `pointer`,
/// and returns a reader positioned on the body.
///
/// # Errors
///
/// Not an object, a missing or different `kind`, a missing `schema_version`
/// (`Invalid`), or any version but the supported one (`Incompatible`).
pub(crate) fn header<'a>(
    value: &'a Json,
    kind: &str,
    pointer: &str,
) -> Result<Fields<'a>, DocumentError> {
    read_header(value, kind, pointer, false, &[])
}

fn read_header<'a>(
    value: &'a Json,
    kind: &str,
    pointer: &str,
    reads_v1: bool,
    earlier: &[u32],
) -> Result<Fields<'a>, DocumentError> {
    let mut fields = Fields::new(value, pointer, kind).map_err(DocumentError::Invalid)?;
    match fields.object.get("kind") {
        Some(found) if found.as_str() == Some(kind) => {}
        None => {
            return Err(DocumentError::one(
                "missing-field",
                &child_pointer(pointer, "kind"),
                format_args!("is required: a {kind} names its kind"),
            ));
        }
        Some(found) => {
            return Err(DocumentError::one(
                "wrong-kind",
                &child_pointer(pointer, "kind"),
                format_args!("is {}, expected '{kind}'", repr(Some(found))),
            ));
        }
    }
    let expected = supported(kind);
    match fields.object.get("schema_version") {
        None => {
            return Err(DocumentError::one(
                "missing-field",
                &child_pointer(pointer, "schema_version"),
                format_args!("is required: a {kind} names its version"),
            ));
        }
        Some(found) if found.as_u64() == Some(u64::from(expected)) => {}
        Some(found) if reads_v1 && found.as_u64() == Some(1) => {}
        Some(found) if found.as_u64().is_some_and(|version| earlier.iter().any(|earlier| u64::from(*earlier) == version)) => {}
        Some(found) => {
            return Err(DocumentError::Incompatible {
                kind: kind.to_owned(),
                found: canonical(found),
                supported: expected,
            });
        }
    }
    fields.seen.extend(["kind", "schema_version"]);
    Ok(fields)
}

/// A strict reader over one JSON object's members.
///
/// Each read records a problem instead of failing, so one pass reports every
/// problem; [`Fields::finish`] adds the unknown fields and returns them all.
pub struct Fields<'a> {
    object: &'a Object,
    pointer: String,
    seen: Vec<&'a str>,
    problems: Vec<Problem>,
}

impl<'a> Fields<'a> {
    /// A reader over `value`, which must be an object; `what` names it in the
    /// problem.
    ///
    /// # Errors
    ///
    /// One `invalid-field` problem when `value` is not an object.
    pub fn new(value: &'a Json, pointer: &str, what: &str) -> Result<Self, Vec<Problem>> {
        match value.as_object() {
            Some(object) => Ok(Self {
                object,
                pointer: pointer.to_owned(),
                seen: Vec::new(),
                problems: Vec::new(),
            }),
            None => Err(vec![problem(
                "invalid-field",
                pointer,
                format_args!("must be a {what} object"),
            )]),
        }
    }

    pub fn pointer(&self) -> &str {
        &self.pointer
    }

    pub(crate) fn schema_version(&self) -> Option<u64> {
        self.object.get("schema_version")?.as_u64()
    }

    /// The pointer of member `name`.
    pub fn at(&self, name: &str) -> String {
        child_pointer(&self.pointer, name)
    }

    /// A required member: absent and `null` are both problems.
    pub fn required<T>(
        &mut self,
        name: &'a str,
        read: impl FnOnce(&'a Json, &str) -> Result<T, Vec<Problem>>,
    ) -> Option<T> {
        match self.optional(name, read) {
            Some(Some(value)) => Some(value),
            Some(None) => {
                let at = self.at(name);
                self.problems
                    .push(problem("missing-field", &at, "is required"));
                None
            }
            None => None,
        }
    }

    /// An optional member: `Some(None)` when absent. An explicit `null` is a
    /// problem, never absence.
    pub fn optional<T>(
        &mut self,
        name: &'a str,
        read: impl FnOnce(&'a Json, &str) -> Result<T, Vec<Problem>>,
    ) -> Option<Option<T>> {
        self.seen.push(name);
        let at = self.at(name);
        match self.object.get(name) {
            None => Some(None),
            Some(Json::Null) => {
                self.problems.push(problem(
                    "null-field",
                    &at,
                    "is null; omit an optional field instead",
                ));
                None
            }
            Some(value) => match read(value, &at) {
                Ok(value) => Some(Some(value)),
                Err(found) => {
                    self.problems.extend(found);
                    None
                }
            },
        }
    }

    /// A member that must be present and may be an explicit `null`
    /// (`Some(None)`); absence is a `missing-field` problem, never `null`.
    pub fn nullable<T>(
        &mut self,
        name: &'a str,
        read: impl FnOnce(&'a Json, &str) -> Result<T, Vec<Problem>>,
    ) -> Option<Option<T>> {
        self.seen.push(name);
        let at = self.at(name);
        match self.object.get(name) {
            None => {
                self.problems.push(problem(
                    "missing-field",
                    &at,
                    "is required; write null when there is no value",
                ));
                None
            }
            Some(Json::Null) => Some(None),
            Some(value) => match read(value, &at) {
                Ok(value) => Some(Some(value)),
                Err(found) => {
                    self.problems.extend(found);
                    None
                }
            },
        }
    }

    /// Records a cross-field problem against member `name`.
    pub fn problem(&mut self, name: &str, code: &str, detail: impl fmt::Display) {
        let at = self.at(name);
        self.problems.push(problem(code, &at, detail));
    }

    /// Every problem recorded, plus one per unknown member in code-point
    /// order.
    ///
    /// # Errors
    ///
    /// `Invalid` with every problem, when there is any.
    pub fn finish(self) -> Result<(), DocumentError> {
        let mut problems = self.problems;
        for (name, _) in self.object.sorted() {
            if !self.seen.iter().any(|known| name == *known) {
                let name = name.to_string_lossy();
                problems.push(problem(
                    "unknown-field",
                    &child_pointer(&self.pointer, &name),
                    "is not a field of this document",
                ));
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(DocumentError::Invalid(problems))
        }
    }

    /// [`Self::finish`] for a nested object, whose problems join its parent's.
    pub(crate) fn finish_nested(self) -> Result<(), Vec<Problem>> {
        self.finish().map_err(|error| error.problems().to_vec())
    }
}

/// Reads a nested object with `read`, which must consume every member.
pub fn nested<'a, T>(
    value: &'a Json,
    pointer: &str,
    what: &str,
    read: impl FnOnce(&mut Fields<'a>) -> Option<T>,
) -> Result<T, Vec<Problem>> {
    let mut fields = Fields::new(value, pointer, what)?;
    let read = read(&mut fields);
    fields.finish_nested()?;
    read.ok_or_else(Vec::new)
}

fn invalid<T>(pointer: &str, detail: impl fmt::Display) -> Result<T, Vec<Problem>> {
    Err(vec![problem("invalid-field", pointer, detail)])
}

/// A non-empty string holding no lone surrogate.
pub fn string(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text) if !text.is_empty() => Ok(text.to_owned()),
        Some(_) => invalid(pointer, "must be a non-empty string"),
        None => invalid(
            pointer,
            format_args!("must be a non-empty string, not {}", repr(Some(value))),
        ),
    }
}

/// A strict SHA-256 digest: 64 lowercase hex digits.
pub fn sha256(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text) if is_sha256(text) => Ok(text.to_owned()),
        _ => invalid(
            pointer,
            format_args!(
                "must be a SHA-256 digest (64 lowercase hex digits), not {}",
                repr(Some(value))
            ),
        ),
    }
}

/// A full 40-hex Git object ID.
pub fn git_object(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text) if is_git_sha(text) => Ok(text.to_owned()),
        _ => invalid(
            pointer,
            format_args!("must be a full Git object ID, not {}", repr(Some(value))),
        ),
    }
}

/// An original-generation hex identity (8 to 64 lowercase hex digits), as a
/// string; the original validators' `str()` coercion is not inherited.
pub fn hex_identity(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text) if is_identity(text) => Ok(text.to_owned()),
        _ => invalid(
            pointer,
            format_args!("must be a hex identity string, not {}", repr(Some(value))),
        ),
    }
}

/// A non-negative integer token in `u64` range (never a float or boolean).
pub fn count(value: &Json, pointer: &str) -> Result<u64, Vec<Problem>> {
    match value.as_u64() {
        Some(number) => Ok(number),
        None => invalid(
            pointer,
            format_args!("must be a non-negative integer, not {}", repr(Some(value))),
        ),
    }
}

/// A positive integer token.
pub fn positive(value: &Json, pointer: &str) -> Result<u64, Vec<Problem>> {
    match value.as_u64() {
        Some(number) if number > 0 => Ok(number),
        _ => invalid(
            pointer,
            format_args!("must be a positive integer, not {}", repr(Some(value))),
        ),
    }
}

/// A string from a fixed vocabulary.
pub fn one_of(
    allowed: &'static [&'static str],
) -> impl Fn(&Json, &str) -> Result<String, Vec<Problem>> {
    move |value, pointer| match value.as_str() {
        Some(text) if allowed.contains(&text) => Ok(text.to_owned()),
        _ => invalid(
            pointer,
            format_args!("is {}, expected one of {allowed:?}", repr(Some(value))),
        ),
    }
}

/// An array whose every element `read` accepts. Every element is read, so a
/// mix of valid and invalid elements reports each invalid one; none is
/// filtered away.
pub fn array<'a, T>(
    value: &'a Json,
    pointer: &str,
    mut read: impl FnMut(&'a Json, &str) -> Result<T, Vec<Problem>>,
) -> Result<Vec<T>, Vec<Problem>> {
    let Some(items) = value.as_array() else {
        return invalid(
            pointer,
            format_args!("must be a list, not {}", repr(Some(value))),
        );
    };
    let mut values = Vec::with_capacity(items.len());
    let mut problems = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match read(item, &index_pointer(pointer, index)) {
            Ok(value) => values.push(value),
            Err(found) => problems.extend(found),
        }
    }
    if problems.is_empty() {
        Ok(values)
    } else {
        Err(problems)
    }
}

/// A list of non-empty strings, sorted and unique, so that its canonical
/// form has one spelling.
pub fn sorted_strings(value: &Json, pointer: &str) -> Result<Vec<String>, Vec<Problem>> {
    let items = array(value, pointer, string)?;
    if items.windows(2).any(|pair| pair[0] >= pair[1]) {
        return invalid(pointer, "must be sorted and free of duplicates");
    }
    Ok(items)
}

/// An array of strings, for writing.
pub(crate) fn string_array(items: &[String]) -> Json {
    Json::Array(items.iter().map(|item| Json::string(item)).collect())
}
