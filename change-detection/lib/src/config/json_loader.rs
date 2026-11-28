//! Strict JSON: duplicate keys (compared after unescaping, so `"a"` and
//! `"a"` collide) and trailing tokens are rejected.

use std::cell::Cell;
use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};

use super::{Kind, Mapping, Member, Problem, Value};
use crate::report::DiagnosticCode;

pub(super) fn load(text: &str) -> Result<Value, Vec<Problem>> {
    let fault = Cell::new(None);
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let located = |error: &serde_json::Error, code: DiagnosticCode| {
        vec![Problem::new(code, byte_at(text, error.line(), error.column()))]
    };
    let value = Strict { fault: &fault }
        .deserialize(&mut deserializer)
        .map_err(|error| located(&error, fault.get().unwrap_or(DiagnosticCode::MalformedDocument)))?;
    deserializer
        .end()
        .map_err(|error| located(&error, DiagnosticCode::TrailingContent))?;
    Ok(value)
}

/// The byte range at serde_json's one-based `line` and byte `column`;
/// `None` when the parser gave no position.
fn byte_at(text: &str, line: usize, column: usize) -> Option<std::ops::Range<usize>> {
    if line == 0 {
        return None;
    }
    let mut start = 0;
    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }
    let byte = (start + column.saturating_sub(1)).min(text.len());
    Some(byte..byte)
}

#[derive(Clone, Copy)]
struct Strict<'a> {
    /// Set when this visitor rejects input, so the code survives serde's
    /// error type.
    fault: &'a Cell<Option<DiagnosticCode>>,
}

impl<'de> DeserializeSeed<'de> for Strict<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Strict<'_> {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::new(Kind::Null, None))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(Value::new(Kind::Boolean(value), None))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(Value::new(Kind::Integer(value.into()), None))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(Value::new(Kind::Integer(value.into()), None))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        Ok(Value::new(Kind::Float(value), None))
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(Value::new(Kind::String(value.to_owned()), None))
    }

    fn visit_string<E>(self, value: String) -> Result<Value, E> {
        Ok(Value::new(Kind::String(value), None))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(self)? {
            items.push(item);
        }
        Ok(Value::new(Kind::Array(items), None))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut mapping = Mapping::new();
        while let Some(key) = map.next_key::<String>()? {
            if mapping.contains_key(&key) {
                self.fault.set(Some(DiagnosticCode::DuplicateKey));
                return Err(A::Error::custom("duplicate key"));
            }
            let value = map.next_value_seed(self)?;
            mapping.insert(key, Member { key_span: None, value });
        }
        Ok(Value::new(Kind::Mapping(mapping), None))
    }
}
