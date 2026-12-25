//! Lossless strict JSON, canonical bytes, and SHA-256 identities,
//! byte-compatible with `scripts/ci/schema.py::{loads_strict, canonical,
//! identity, observation_identity}`.
//!
//! `serde_json::Value` cannot be the identity representation: it collapses
//! `1` and `1.0`, rounds large integers, and has no place for a lone
//! surrogate escape, and each of those changes an observation's ID. [`Json`]
//! keeps number lexemes and code points until canonicalization. The frozen
//! parity corpus under `evidence-client/tests/fixtures/parity/` is the
//! contract; `evidence-client/docs/contracts.md` describes the rules.

mod loader;
pub(crate) mod python;
mod value;

pub use loader::{LOADER_PROBLEM_CODES, MAX_DEPTH, MAX_INTEGER_DIGITS, load_strict};
pub use value::{CodePoints, Json, JsonString, Number, Object, child_pointer, index_pointer};

use python::{Infinity, number_text};

/// One located reason input was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// A stable kebab-case code. Validators use the text before the first
    /// `:` of `message`, as the Python problem strings begin with their code.
    pub code: String,
    /// RFC 6901 pointer into the document (`""` is the whole document).
    pub pointer: String,
    pub message: String,
}

impl Problem {
    pub fn new(code: &str, pointer: &str, message: String) -> Self {
        Self {
            code: code.to_owned(),
            pointer: pointer.to_owned(),
            message,
        }
    }

    /// A problem whose code is the text of `message` before its first `:`.
    pub(crate) fn coded(pointer: &str, message: String) -> Self {
        let code = message
            .split_once(':')
            .map_or(message.as_str(), |(code, _)| code)
            .to_owned();
        Self {
            code,
            pointer: pointer.to_owned(),
            message,
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pointer = if self.pointer.is_empty() {
            "(document)"
        } else {
            &self.pointer
        };
        write!(formatter, "{pointer}: {}", self.message)
    }
}

/// Python's `json.dumps(value, sort_keys=True, separators=(",", ":"))`:
/// ASCII-escaped, keys sorted by code point, numbers as Python re-serializes
/// them.
///
/// Total, like the Python: a float lexeme that overflows renders as
/// `Infinity`, which is why [`load_strict`] refuses such lexemes.
pub fn canonical(value: &Json) -> String {
    let mut text = String::new();
    write(&mut text, value);
    text
}

/// Python's `json.dumps(value, separators=(",", ":"))`: the compact form
/// with members in document order rather than sorted, ASCII-escaped. This is
/// how the planner prints its stdout projection, whose member order is part of
/// the byte contract readers compare.
pub fn compact(value: &Json) -> String {
    let mut text = String::new();
    write_ordered(&mut text, value);
    text
}

fn write_ordered(text: &mut String, value: &Json) {
    match value {
        Json::Array(items) => {
            text.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                write_ordered(text, item);
            }
            text.push(']');
        }
        Json::Object(object) => {
            text.push('{');
            for (index, (key, member)) in object.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                quote(text, key);
                text.push(':');
                write_ordered(text, member);
            }
            text.push('}');
        }
        scalar => write(text, scalar),
    }
}

/// Lowercase SHA-256 hex of `text`'s UTF-8 bytes (`schema.identity`).
pub fn identity(text: &str) -> String {
    biscuit_hash::sha256_hash_bytes(text.as_bytes())
}

/// An observation's identity: the identity of its canonical text without
/// `observation_id`, which is what its `observation_id` must equal.
pub fn observation_identity(observation: &Object) -> String {
    identity(&observation_canonical(observation).1)
}

/// An observation's canonical text, and the canonical text of its content
/// without `observation_id`, rendered in one pass over its members.
pub fn observation_canonical(observation: &Object) -> (String, String) {
    let mut whole = String::from("{");
    let mut without = String::from("{");
    for (key, value) in observation.sorted() {
        let mut member = String::new();
        quote(&mut member, key);
        member.push(':');
        write(&mut member, value);
        if whole.len() > 1 {
            whole.push(',');
        }
        whole.push_str(&member);
        if key != "observation_id" {
            if without.len() > 1 {
                without.push(',');
            }
            without.push_str(&member);
        }
    }
    whole.push('}');
    without.push('}');
    (whole, without)
}

fn write(text: &mut String, value: &Json) {
    match value {
        Json::Null => text.push_str("null"),
        Json::Bool(true) => text.push_str("true"),
        Json::Bool(false) => text.push_str("false"),
        Json::Number(number) => text.push_str(&number_text(number, Infinity::Json)),
        Json::String(string) => quote(text, string),
        Json::Array(items) => {
            text.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                write(text, item);
            }
            text.push(']');
        }
        Json::Object(object) => {
            text.push('{');
            for (index, (key, member)) in object.sorted().into_iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                quote(text, key);
                text.push(':');
                write(text, member);
            }
            text.push('}');
        }
    }
}

/// `json.dumps` with `ensure_ascii=True`: every UTF-16 unit outside printable
/// ASCII becomes `\uXXXX`, so an astral code point becomes a surrogate pair
/// and a lone surrogate stays one escape.
fn quote(text: &mut String, string: &JsonString) {
    text.push('"');
    let plain = |byte: &u8| (0x20..=0x7e).contains(byte) && *byte != b'"' && *byte != b'\\';
    if string.wtf8().iter().all(plain) {
        // All printable ASCII, hence valid UTF-8.
        text.push_str(string.as_str().unwrap_or_default());
    } else {
        for point in string.code_points() {
            match point {
                0x22 => text.push_str("\\\""),
                0x5c => text.push_str("\\\\"),
                0x08 => text.push_str("\\b"),
                0x0c => text.push_str("\\f"),
                0x0a => text.push_str("\\n"),
                0x0d => text.push_str("\\r"),
                0x09 => text.push_str("\\t"),
                0x20..=0x7e => text.push(char::from(point as u8)),
                0x10000.. => {
                    let offset = point - 0x10000;
                    text.push_str(&format!(
                        "\\u{:04x}\\u{:04x}",
                        0xd800 + (offset >> 10),
                        0xdc00 + (offset & 0x3ff)
                    ));
                }
                _ => text.push_str(&format!("\\u{point:04x}")),
            }
        }
    }
    text.push('"');
}
