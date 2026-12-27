//! The recorded answers to one question per read operation, about the corpus in
//! `two_profiles.json`.
//!
//! The tests of the CLI and of the MCP server cannot run each other's program.
//! Both compare theirs with the same file, `two_profiles_answers.json`, and so
//! with each other. It maps an operation to its `arguments` and its `reply`.

use serde_json::{Value, json};
use uuid::Uuid;

/// When every question is asked. A relative time counts back from it.
pub const NOW: &str = "2026-12-24T02:16:00Z";

pub fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

/// The arguments and the settled reply that `answers` records for `operation`.
pub fn recorded(answers: &str, operation: &str) -> (Value, Value) {
    let mut answers: Value = serde_json::from_str(answers).unwrap();
    let mut answer = answers[operation].take();
    assert!(answer.is_object(), "no answer is recorded for {operation}");
    (answer["arguments"].take(), answer["reply"].take())
}

/// A reply without what may differ between two askings of one question.
pub fn settled(mut value: Value) -> Value {
    assert!(text(&value["request_id"]).parse::<Uuid>().is_ok(), "{value:#}");
    value["request_id"] = json!("-");
    for (parent, field) in [("/data", "uptime_seconds"), ("/data/storage", "file_bytes")] {
        if let Some(found) = value.pointer_mut(parent).and_then(|parent| parent.get_mut(field)) {
            *found = json!(0);
        }
    }
    value
}
