//! Strict decoder for `cargo nextest list --message-format json`.
//!
//! Every field the selection reads must be present with its exact type; a
//! listing that is truncated, repeats a key, or carries trailing content is
//! rejected rather than read as fewer tests. Fields the selection does not
//! read are accepted whatever they hold.

use std::fmt;

use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};

/// One decoded listing: every suite, in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listing {
    pub suites: Vec<Suite>,
}

/// One test binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Suite {
    pub binary_id: String,
    pub binary_name: String,
    pub kind: String,
    pub package_name: String,
    /// The Cargo manifest directory the binary runs in.
    pub cwd: String,
    pub status: SuiteStatus,
    /// Always empty for a skipped suite.
    pub cases: Vec<Case>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SuiteStatus {
    Listed,
    /// Excluded by a binary-level filter, so never built into the listing.
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Case {
    pub name: String,
    pub ignored: bool,
    pub filter_match: FilterMatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilterMatch {
    Matches,
    Mismatch,
}

/// Why a listing was rejected. `location` is a JSON pointer
/// (`/rust-suites/alpha/testcases/tests::one/ignored`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ListingError {
    #[error("the listing is not valid JSON (line {line}, column {column})")]
    Syntax { line: usize, column: usize },
    #[error("content follows the listing document (line {line}, column {column})")]
    TrailingContent { line: usize, column: usize },
    #[error("`{location}` repeats the key `{key}`")]
    DuplicateKey { location: String, key: String },
    #[error("`{location}` is missing")]
    MissingField { location: String },
    #[error("`{location}` is null")]
    NullField { location: String },
    #[error("`{location}` must be {expected}")]
    WrongType {
        location: String,
        expected: &'static str,
    },
    #[error("`{location}` has the unknown value `{value}`")]
    UnknownValue { location: String, value: String },
    #[error("`{location}` does not identify the same binary as its suite")]
    ConflictingIdentity { location: String },
}

impl ListingError {
    /// The stable token an author matches in `err.detail.reason`.
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Syntax { .. } => "malformed_json",
            Self::TrailingContent { .. } => "trailing_content",
            Self::DuplicateKey { .. } => "duplicate_key",
            Self::MissingField { .. } => "missing_field",
            Self::NullField { .. } => "null_field",
            Self::WrongType { .. } => "wrong_type",
            Self::UnknownValue { .. } => "unknown_value",
            Self::ConflictingIdentity { .. } => "conflicting_binary_identity",
        }
    }

    /// The JSON pointer of the offending value; `None` for a document-level
    /// syntax error.
    pub fn location(&self) -> Option<&str> {
        match self {
            Self::Syntax { .. } | Self::TrailingContent { .. } => None,
            Self::DuplicateKey { location, .. }
            | Self::MissingField { location }
            | Self::NullField { location }
            | Self::WrongType { location, .. }
            | Self::UnknownValue { location, .. }
            | Self::ConflictingIdentity { location } => Some(location),
        }
    }
}

/// Decodes one listing document.
pub(crate) fn decode_listing(text: &str) -> Result<Listing, ListingError> {
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let document = Json::deserialize(&mut deserializer).map_err(|error| ListingError::Syntax {
        line: error.line(),
        column: error.column(),
    })?;
    deserializer
        .end()
        .map_err(|error| ListingError::TrailingContent {
            line: error.line(),
            column: error.column(),
        })?;

    let root = Pointer::root();
    let top = object(&document, &root)?;
    unique(top, &root)?;
    let suites_at = root.child("rust-suites");
    let suites = object(required(top, "rust-suites", &root)?, &suites_at)?;
    unique(suites, &suites_at)?;
    let suites = suites
        .iter()
        .map(|(key, value)| suite(key, value, &suites_at.child(key)))
        .collect::<Result<_, _>>()?;
    Ok(Listing { suites })
}

fn suite(key: &str, value: &Json, at: &Pointer) -> Result<Suite, ListingError> {
    let members = object(value, at)?;
    unique(members, at)?;
    let text = |name: &str| -> Result<String, ListingError> {
        let child = at.child(name);
        string(required(members, name, at)?, &child).map(str::to_owned)
    };
    let binary_id = text("binary-id")?;
    let package_name = text("package-name")?;
    // nextest keys each suite by its binary ID, which starts with the package
    // name; anything else would let one suite stand in for another.
    let owned_by_package = binary_id == package_name
        || binary_id
            .strip_prefix(package_name.as_str())
            .is_some_and(|rest| rest.starts_with("::"));
    if binary_id != key || !owned_by_package {
        return Err(ListingError::ConflictingIdentity {
            location: at.child("binary-id").0,
        });
    }
    let binary_name = text("binary-name")?;
    let kind = text("kind")?;
    let cwd = text("cwd")?;
    let status_at = at.child("status");
    let status = match string(required(members, "status", at)?, &status_at)? {
        "listed" => SuiteStatus::Listed,
        "skipped" => SuiteStatus::Skipped,
        other => {
            return Err(ListingError::UnknownValue {
                location: status_at.0,
                value: other.to_owned(),
            });
        }
    };

    let cases_at = at.child("testcases");
    let cases = match (status, field(members, "testcases")) {
        (SuiteStatus::Skipped, None) => Vec::new(),
        (_, None) => {
            return Err(ListingError::MissingField {
                location: cases_at.0,
            });
        }
        (_, Some(Json::Null)) => {
            return Err(ListingError::NullField {
                location: cases_at.0,
            });
        }
        (status, Some(value)) => {
            let members = object(value, &cases_at)?;
            unique(members, &cases_at)?;
            let cases = members
                .iter()
                .map(|(name, value)| case(name, value, &cases_at.child(name)))
                .collect::<Result<Vec<_>, _>>()?;
            if status == SuiteStatus::Skipped {
                Vec::new()
            } else {
                cases
            }
        }
    };

    Ok(Suite {
        binary_id,
        binary_name,
        kind,
        package_name,
        cwd,
        status,
        cases,
    })
}

fn case(name: &str, value: &Json, at: &Pointer) -> Result<Case, ListingError> {
    let members = object(value, at)?;
    unique(members, at)?;
    let ignored_at = at.child("ignored");
    let ignored = match required(members, "ignored", at)? {
        Json::Bool(value) => *value,
        _ => {
            return Err(ListingError::WrongType {
                location: ignored_at.0,
                expected: "a boolean",
            });
        }
    };
    let filter_at = at.child("filter-match");
    let filter = object(required(members, "filter-match", at)?, &filter_at)?;
    unique(filter, &filter_at)?;
    let status_at = filter_at.child("status");
    let filter_match = match string(required(filter, "status", &filter_at)?, &status_at)? {
        "matches" => FilterMatch::Matches,
        "mismatch" => FilterMatch::Mismatch,
        other => {
            return Err(ListingError::UnknownValue {
                location: status_at.0,
                value: other.to_owned(),
            });
        }
    };
    Ok(Case {
        name: name.to_owned(),
        ignored,
        filter_match,
    })
}

fn field<'a>(members: &'a [(String, Json)], name: &str) -> Option<&'a Json> {
    members
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

/// The named member, which must be present and non-null.
fn required<'a>(
    members: &'a [(String, Json)],
    name: &str,
    at: &Pointer,
) -> Result<&'a Json, ListingError> {
    match field(members, name) {
        None => Err(ListingError::MissingField {
            location: at.child(name).0,
        }),
        Some(Json::Null) => Err(ListingError::NullField {
            location: at.child(name).0,
        }),
        Some(value) => Ok(value),
    }
}

fn object<'a>(value: &'a Json, at: &Pointer) -> Result<&'a [(String, Json)], ListingError> {
    match value {
        Json::Object(members) => Ok(members),
        Json::Null => Err(ListingError::NullField {
            location: at.0.clone(),
        }),
        _ => Err(ListingError::WrongType {
            location: at.0.clone(),
            expected: "an object",
        }),
    }
}

fn string<'a>(value: &'a Json, at: &Pointer) -> Result<&'a str, ListingError> {
    match value {
        Json::String(text) => Ok(text),
        _ => Err(ListingError::WrongType {
            location: at.0.clone(),
            expected: "a string",
        }),
    }
}

fn unique(members: &[(String, Json)], at: &Pointer) -> Result<(), ListingError> {
    let mut seen = std::collections::HashSet::with_capacity(members.len());
    for (key, _) in members {
        if !seen.insert(key.as_str()) {
            return Err(ListingError::DuplicateKey {
                location: at.0.clone(),
                key: key.clone(),
            });
        }
    }
    Ok(())
}

/// An RFC 6901 JSON pointer.
struct Pointer(String);

impl Pointer {
    fn root() -> Self {
        Self(String::new())
    }

    fn child(&self, key: &str) -> Self {
        Self(format!(
            "{}/{}",
            self.0,
            key.replace('~', "~0").replace('/', "~1")
        ))
    }
}

/// A JSON value whose objects keep every member in document order, so a
/// repeated key stays visible (`serde_json::Value` keeps only the last).
enum Json {
    Null,
    Bool(bool),
    Number,
    String(String),
    Array,
    Object(Vec<(String, Json)>),
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(JsonVisitor)
    }
}

struct JsonVisitor;

impl<'de> Visitor<'de> for JsonVisitor {
    type Value = Json;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Json, E> {
        Ok(Json::Null)
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Json, E> {
        Ok(Json::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Json, E> {
        Ok(Json::Number)
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Json, E> {
        Ok(Json::Number)
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Json, E> {
        Ok(Json::Number)
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Json, E> {
        Ok(Json::String(value.to_owned()))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Json, E> {
        Ok(Json::String(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
        // Arrays are never read; their elements are still parsed so that the
        // document as a whole must be well-formed.
        while seq.next_element::<Json>()?.is_some() {}
        Ok(Json::Array)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
        let mut members = Vec::new();
        while let Some((key, value)) = map.next_entry::<String, Json>()? {
            members.push((key, value));
        }
        Ok(Json::Object(members))
    }
}
