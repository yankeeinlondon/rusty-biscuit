//! JSON Schema for request arguments.
//!
//! A schema tells a caller, such as an AI agent, how to write an argument
//! before it is sent. It never refuses what decoding accepts. Decoding remains
//! the authority: some rules, such as where a wildcard may stand, are only
//! described in words.

use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::model::{Cursor, Seq};
use crate::profile::{ProfileId, Qos};
use crate::secret::Redacted;
use crate::time::TimeBound;
use crate::topic::{TopicFilter, TopicName, TopicPrefix};
use crate::wire::{Bounded, SearchScope, WatchTimeout};

/// A type that can be an argument, or the arguments of one operation.
pub(crate) trait Schema {
    fn schema() -> Value;
}

macro_rules! schemas {
    ($($name:ty => $schema:tt;)+) => {
        $(impl Schema for $name {
            fn schema() -> Value {
                json!($schema)
            }
        })+
    };
}

schemas! {
    bool => { "type": "boolean" };
    u64 => { "type": "integer", "minimum": 0 };
    String => { "type": "string", "minLength": 1 };
    Redacted => { "type": "string" };
    Uuid => { "type": "string", "format": "uuid" };
    Qos => { "type": "integer", "enum": [0, 1] };
    SearchScope => { "type": "string", "enum": ["latest", "history"] };
    ProfileId => {
        "type": "string", "pattern": "^[a-z][a-z0-9_-]{0,31}$",
        "description": "The ID of a configured broker.",
    };
    TopicName => {
        "type": "string", "minLength": 1, "pattern": "^[^+#]*$",
        "description": "One exact topic, without wildcards.",
    };
    TopicPrefix => {
        "type": "string", "minLength": 1, "pattern": "^[^+#]*$",
        "description": "The literal start of a topic, without wildcards.",
    };
    TopicFilter => {
        "type": "string", "minLength": 1,
        "description": "An MQTT topic filter: `+` stands for one whole level, and `#`, only as the last level, for everything below.",
    };
    Seq => {
        "type": "string", "pattern": "^(0|[1-9][0-9]*)$",
        "description": "A message ID: the `seq` of a message, as a decimal string.",
    };
    Cursor => {
        "type": "string", "minLength": 1, "pattern": "^[A-Za-z0-9_.-]*$",
        "description": "The `next_cursor` of the previous page. Repeat every other argument unchanged, except `limit`.",
    };
    TimeBound => {
        "type": "string", "minLength": 2,
        "description": "A duration back from now, such as `90s`, `15m`, `6h`, or `7d`, or an RFC 3339 time with an offset.",
    };
    WatchTimeout => {
        "type": "string", "pattern": "^[0-9]+[smhd]$",
        "description": "From `1s` to `30s`.",
    };
}

impl<const MIN: u32, const MAX: u32> Schema for Bounded<MIN, MAX> {
    fn schema() -> Value {
        json!({ "type": "integer", "minimum": MIN, "maximum": MAX })
    }
}

/// Collects the properties of an arguments object.
#[derive(Default)]
pub(crate) struct Properties {
    properties: Map<String, Value>,
    required: Vec<&'static str>,
}

impl Properties {
    pub(crate) fn add<T: Schema>(&mut self, name: &'static str, required: bool, notes: &[&str]) {
        let mut schema = T::schema();
        let general = schema.get("description").and_then(Value::as_str).unwrap_or_default();
        let sentences: Vec<&str> = std::iter::once(general)
            .chain(notes.iter().map(|note| note.trim()))
            .filter(|sentence| !sentence.is_empty())
            .collect();
        if !sentences.is_empty() {
            schema["description"] = sentences.join(" ").into();
        }
        self.properties.insert(name.to_string(), schema);
        if required {
            self.required.push(name);
        }
    }

    pub(crate) fn finish(self) -> Value {
        json!({
            "type": "object",
            "properties": self.properties,
            "required": self.required,
            "additionalProperties": false,
        })
    }
}
