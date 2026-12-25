//! JSON document helpers over [`evidence_client::canonical::Json`].
//!
//! The planner builds plans as ordered JSON objects, as the Python reference
//! builds dicts: member order is insertion order (it is visible in the stdout
//! projection) and the canonical plan sorts keys when written. These helpers
//! keep the ported code close to the reference's dict access.

pub use evidence_client::canonical::{Json, JsonString, Number, Object, canonical, compact, identity};

use crate::error::{PlanError, Result};

/// Builds an [`Object`] from `key => value` pairs in insertion order.
///
/// ```
/// use ci_planner::{obj, doc::Json};
/// let cell = obj! { "package" => "sniff", "reusable" => true };
/// assert_eq!(cell.get("package").and_then(Json::as_str), Some("sniff"));
/// ```
#[macro_export]
macro_rules! obj {
    () => { $crate::doc::Object::new() };
    ($($key:expr => $value:expr),+ $(,)?) => {{
        let mut object = $crate::doc::Object::new();
        $( object.insert($key, $crate::doc::Json::from($value)); )+
        object
    }};
}

/// A JSON array of strings.
pub fn strings<I, S>(items: I) -> Json
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    Json::Array(items.into_iter().map(|item| Json::string(item.as_ref())).collect())
}

/// Typed reads of an object member, failing with a runtime error that names
/// the member, for documents the planner itself produced or already validated.
pub trait ObjectExt {
    fn str_of(&self, key: &str) -> Option<&str>;
    fn bool_of(&self, key: &str) -> Option<bool>;
    fn array_of(&self, key: &str) -> Option<&[Json]>;
    fn object_of(&self, key: &str) -> Option<&Object>;
    /// The member's strings, when it is an array holding only strings.
    fn strings_of(&self, key: &str) -> Option<Vec<String>>;
    fn require_str(&self, key: &str) -> Result<&str>;
}

impl ObjectExt for Object {
    fn str_of(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Json::as_str)
    }

    fn bool_of(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Json::as_bool)
    }

    fn array_of(&self, key: &str) -> Option<&[Json]> {
        self.get(key).and_then(Json::as_array)
    }

    fn object_of(&self, key: &str) -> Option<&Object> {
        self.get(key).and_then(Json::as_object)
    }

    fn strings_of(&self, key: &str) -> Option<Vec<String>> {
        self.array_of(key)?
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect()
    }

    fn require_str(&self, key: &str) -> Result<&str> {
        self.str_of(key)
            .ok_or_else(|| PlanError::runtime(format!("expected a string '{key}'")))
    }
}

/// The text of a key without lone surrogates; planner keys are always text.
pub fn key_text(key: &JsonString) -> String {
    key.to_string_lossy()
}
