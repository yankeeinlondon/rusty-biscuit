//! Repeated keys in JSON-family text.
//!
//! `serde_json::Value` keeps the last of two equal keys, so a reader that
//! must refuse a repeated key deserializes the raw text through
//! [`DuplicateScan`] before it trusts that conversion. Used by sequence data
//! sources and by the provider default-model reader.

/// The first key a JSON-family document repeats within one object, found by
/// deserializing the raw text, since the `serde_json::Value` model has
/// already kept only the last value.
pub(crate) struct DuplicateScan(pub(crate) Option<DuplicateKey>);

/// A repeated key, the path of the object that holds it, and the JSON
/// Pointer of the key's (last) value.
pub(crate) struct DuplicateKey {
    /// The dotted path of the object holding the key; empty at the root.
    pub(crate) path: String,
    pub(crate) key: String,
    pub(crate) pointer: String,
}

impl<'de> serde::Deserialize<'de> for DuplicateScan {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        serde::de::DeserializeSeed::deserialize(ScanAt(String::new(), String::new()), deserializer).map(DuplicateScan)
    }
}

/// Scans the value at one path; the path names nested objects in errors,
/// and the JSON Pointer beside it locates them.
struct ScanAt(String, String);

impl ScanAt {
    fn child(&self, segment: &str) -> Self {
        let path = if self.0.is_empty() { segment.to_string() } else { format!("{}.{segment}", self.0) };
        Self(path, pointer_child(&self.1, segment))
    }
}

/// `pointer` extended by the RFC 6901 segment `segment`.
fn pointer_child(pointer: &str, segment: &str) -> String {
    format!("{pointer}/{}", segment.replace('~', "~0").replace('/', "~1"))
}

impl<'de> serde::de::DeserializeSeed<'de> for ScanAt {
    type Value = Option<DuplicateKey>;

    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for ScanAt {
    type Value = Option<DuplicateKey>;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> { Ok(None) }
    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> { Ok(None) }
    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> { Ok(None) }
    fn visit_i128<E>(self, _: i128) -> Result<Self::Value, E> { Ok(None) }
    fn visit_u128<E>(self, _: u128) -> Result<Self::Value, E> { Ok(None) }
    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> { Ok(None) }
    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> { Ok(None) }
    fn visit_unit<E>(self) -> Result<Self::Value, E> { Ok(None) }
    fn visit_none<E>(self) -> Result<Self::Value, E> { Ok(None) }

    fn visit_some<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut first = None;
        let mut index = 0usize;
        while let Some(found) = seq.next_element_seed(Self(format!("{}[{index}]", self.0), format!("{}/{index}", self.1)))? {
            first = first.or(found);
            index += 1;
        }
        Ok(first)
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut seen = std::collections::HashSet::new();
        let mut first = None;
        while let Some(key) = map.next_key::<String>()? {
            let child = self.child(&key);
            if !seen.insert(key.clone()) && first.is_none() {
                first = Some(DuplicateKey { path: self.0.clone(), pointer: pointer_child(&self.1, &key), key });
            }
            first = first.or(map.next_value_seed(child)?);
        }
        Ok(first)
    }
}
