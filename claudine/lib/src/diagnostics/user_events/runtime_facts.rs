//! The typed facts an `agent/*`, `session/*`, or `system/*` template admits
//! from a loosely typed bag: a run summary's detail or a restored snapshot's.
//!
//! These templates are closed, so a key one does not declare, or a value of
//! another type, would cost the event its message. The lists mirror the
//! shipped declarations under `darkmatter/user-events/{agent,session,system}/`;
//! `tests::agent_session_proofs` and `tests::runtime_proofs` drive every code
//! with a full bag to keep them in step.

use serde_json::{Map, Value};

#[derive(Clone, Copy)]
enum Shape { Text, Texts, Number, Flag }
use Shape::{Flag, Number, Text, Texts};

type Facts = &'static [(&'static str, Shape)];

/// The run identity every template a runtime kind can select declares.
const RUN: Facts = &[("provider", Text), ("model", Text), ("session_id", Text), ("exit_code", Number)];

/// Whether `code` belongs to a family a run summary or a snapshot can
/// select, whose facts are filtered here.
pub(super) fn owns(code: &str) -> bool {
    ["agent/", "session/", "system/"].iter().any(|family| code.starts_with(family))
}

/// The declared facts of the template `code` selects, beyond `reason` and
/// the quotations a producer names itself.
fn admitted(code: &str) -> (Facts, Facts) {
    let own: Facts = match code {
        "agent/exited" => &[("line_shown", Flag)],
        "agent/launch-failed" => &[("operation", Text)],
        "agent/malformed" => &[("count", Number)],
        "agent/missing" => &[("property", Text), ("env_vars", Texts)],
        "agent/not-installed" => &[("line_shown", Flag), ("executable", Text)],
        "agent/out-of-credit" => &[("url", Text)],
        "agent/rate-limited" => &[("status_code", Number), ("reset_at", Text), ("retry_after_ms", Number)],
        "agent/unsupported" => return (&[("provider", Text), ("version", Text)], &[]),
        "session/context/low" => &[],
        "session/incomplete" => &[("limit", Number), ("incomplete_count", Number)],
        "session/interrupted" => return (&[("provider", Text), ("exit_code", Number)], &[("line_shown", Flag), ("operation", Text), ("path", Text), ("signal", Text)]),
        "system/network/failed" => return (&[("provider", Text), ("exit_code", Number)],
            &[("line_shown", Flag), ("operation", Text), ("url", Text), ("status_code", Number), ("attempts", Number)]),
        _ if code.starts_with("system/file/") => return (&[("provider", Text)], &[("operation", Text), ("path", Text)]),
        _ if code.starts_with("agent/not-authorized") => &[("line_shown", Flag), ("auth_kind", Text), ("expired", Flag)],
        _ if code.starts_with("agent/plan-capped") => &[("scope", Text), ("reset_at", Text), ("limit_ms", Number), ("retry_after_ms", Number)],
        _ if code.starts_with("session/runaway") => &[("pattern", Text), ("scope", Text), ("cycle_len", Number), ("repeats", Number),
            ("lines", Number), ("bytes", Number)],
        _ if code.starts_with("session/timed-out") => &[("line_shown", Flag), ("limit_ms", Number)],
        _ => return (&[], &[]),
    };
    (RUN, own)
}

/// The members of `bag` the template `code` selects declares, each with its
/// declared type. Text is masked; everything else in the bag is dropped.
pub(super) fn retained(code: &str, bag: &Value) -> Map<String, Value> {
    let (run, own) = admitted(code);
    run.iter().chain(own).filter_map(|(key, shape)| {
        let value = bag.get(*key)?;
        let kept = match shape {
            Text => Value::String(super::safe(value.as_str()?)),
            Texts => {
                let items = value.as_array()?.iter().map(|item| item.as_str().map(super::safe)).collect::<Option<Vec<_>>>()?;
                if items.is_empty() { return None; }
                serde_json::json!(items)
            }
            Number => value.is_number().then(|| value.clone())?,
            Flag => value.is_boolean().then(|| value.clone())?,
        };
        Some(((*key).to_owned(), kept))
    }).collect()
}
