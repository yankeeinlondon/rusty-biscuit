//! Strict JSON decoding.
//!
//! `serde_json` keeps the last of two equal keys when it builds a `Value`, and
//! serde reads an explicit `null` as an absent `Option`. A request must do
//! neither.

use std::fmt;

use serde::de::{self, DeserializeOwned, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Number, Value};
use serde_path_to_error::Segment;

use crate::error::Violation;

/// The longest field name an error repeats. Field names come from the caller.
const MAX_REPORTED_FIELD: usize = 128;

/// Parse `bytes` as one JSON value, refusing a repeated key at any depth.
pub(crate) fn parse(bytes: &[u8]) -> Result<Value, (Option<String>, Violation)> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = Strict.deserialize(&mut deserializer).map_err(|error| {
        let (violation, field) = Violation::from_serde(&error.to_string());
        (field.and_then(reportable), violation)
    })?;
    deserializer.end().map_err(|_| (None, Violation::Syntax))?;
    Ok(value)
}

/// Whether `bytes` are one JSON value without a repeated key at any depth, for
/// messages that another library decodes. Such a library may keep either of two
/// equal keys, so what it acts on could differ from what this program checked.
#[must_use]
pub fn is_unambiguous_json(bytes: &[u8]) -> bool {
    parse(bytes).is_ok()
}

/// Decode a parsed value, naming the field that breaks the target type.
/// `parent` is the path of `value` in the whole document.
pub(crate) fn decode<T: DeserializeOwned>(
    value: Value,
    parent: &str,
) -> Result<T, (Option<String>, Violation)> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let (violation, named) = Violation::from_serde(&error.inner().to_string());
        (reportable(join_path(parent, error.path(), named)), violation)
    })
}

/// The path of a rejected field. `named` is the field serde's message names:
/// a missing field is absent from `path`, an unknown one may end it already.
pub(crate) fn join_path(
    parent: &str,
    path: &serde_path_to_error::Path,
    named: Option<String>,
) -> String {
    let mut joined = parent.to_string();
    let mut last = None;
    let mut push_key = |joined: &mut String, key: &str| {
        if !joined.is_empty() {
            joined.push('.');
        }
        joined.push_str(key);
        last = Some(key.to_string());
    };
    for segment in path {
        match segment {
            Segment::Seq { index } => joined.push_str(&format!("[{index}]")),
            // `toml::Spanned` deserializes through a struct with this field.
            Segment::Map { key } if key.starts_with("$__serde_spanned") => {}
            Segment::Map { key } => push_key(&mut joined, key),
            Segment::Enum { .. } | Segment::Unknown => {}
        }
    }
    if let Some(named) = named
        && last.as_ref() != Some(&named)
    {
        if !joined.is_empty() {
            joined.push('.');
        }
        joined.push_str(&named);
    }
    joined
}

pub(crate) fn reportable(field: String) -> Option<String> {
    let printable = field.bytes().all(|b| b.is_ascii_graphic());
    (!field.is_empty() && field.len() <= MAX_REPORTED_FIELD && printable).then_some(field)
}

/// For `#[serde(default, deserialize_with = "present")]` on an optional field:
/// absent is `None`, and an explicit `null` is an error.
pub(crate) fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

struct Strict;

impl<'de> DeserializeSeed<'de> for Strict {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Strict {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        Number::from_f64(value).map(Value::Number).ok_or_else(|| E::custom(Violation::Syntax))
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_string()))
    }

    fn visit_string<E>(self, value: String) -> Result<Value, E> {
        Ok(Value::String(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = access.next_element_seed(Strict)? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut map = Map::new();
        while let Some(key) = access.next_key::<String>()? {
            if map.contains_key(&key) {
                // Worded like serde's own error so `Violation::from_serde`
                // recovers the key.
                return Err(de::Error::custom(format!("duplicate field `{key}`")));
            }
            let value = access.next_value_seed(Strict)?;
            map.insert(key, value);
        }
        Ok(Value::Object(map))
    }
}
