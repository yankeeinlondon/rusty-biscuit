//! Which detail paths each real producer of a code supplies.
//!
//! The template stays the only detail schema: this index holds no types or
//! message text. Usage checking reads it to decide whether a `detail-usage`
//! entry names a fact some active producer actually sends. Each entry is
//! proven by a test in the owning crate that drives the real producer through
//! [`observed_paths`] and [`check_occurrence`]; a catalog example never proves
//! producer support. Claudine depends on Darkmatter, so its producers are
//! listed here by ID and proven by Claudine's own tests.

use serde_json::Value;

use super::catalog::EventOccurrence;

/// One producer's supply claim for the codes it raises.
#[derive(Debug, Clone, Copy)]
pub struct ProducerContract {
    /// Stable identifier used by the proving tests.
    pub id: &'static str,
    /// The source that owns the producer, for a reader of this index.
    pub owner: &'static str,
    /// Exact active codes this producer raises.
    pub codes: &'static [&'static str],
    /// Declaration leaf paths relative to `detail`, with `[]` for a
    /// collection element (`changed[].property`).
    pub supplies: &'static [&'static str],
}

/// Every indexed producer. A code absent from this index has no proven
/// supply, so `detail-usage` cannot justify its unread facts.
pub const PRODUCER_CONTRACTS: &[ProducerContract] = &[
    ProducerContract {
        id: "darkmatter.lifecycle_error",
        owner: "darkmatter/lib/src/user_events/execution.rs::lifecycle_error",
        codes: &["lifecycle/not-allowed", "lifecycle/not-allowed/shell"],
        supplies: &["reason", "property", "action", "event", "certain"],
    },
    ProducerContract {
        id: "darkmatter.attach_run_failure",
        owner: "darkmatter/lib/src/user_events/execution.rs::attach_run_failure",
        codes: &["lifecycle/not-allowed"],
        supplies: &["reason", "property", "action", "certain"],
    },
    ProducerContract {
        id: "darkmatter.shell_run",
        owner: "darkmatter/lib/src/user_events/execution.rs::error_diagnostics",
        codes: &["lifecycle/not-allowed"],
        supplies: &["reason", "action", "certain"],
    },
    ProducerContract {
        id: "claudine.composition_error",
        owner: "claudine/lib/src/composition/error/user_events.rs::attach_user_event",
        codes: &["lifecycle/not-allowed", "lifecycle/not-allowed/shell", "lifecycle/not-allowed/resume"],
        supplies: &["reason", "property", "action", "event", "certain",
            "changed[].property", "changed[].before", "changed[].after"],
    },
];

/// Leaf paths every indexed producer of exactly `code` may supply.
pub fn supported_paths(code: &str) -> impl Iterator<Item = &'static str> + '_ {
    PRODUCER_CONTRACTS.iter().filter(move |contract| contract.codes.contains(&code))
        .flat_map(|contract| contract.supplies.iter().copied())
}

/// Leaf paths present in `detail`, objects descended and arrays as `[]`.
pub fn observed_paths(detail: &Value) -> Vec<String> {
    fn walk(value: &Value, path: String, out: &mut Vec<String>) {
        match value {
            Value::Object(map) if !map.is_empty() => for (key, child) in map {
                walk(child, if path.is_empty() { key.clone() } else { format!("{path}.{key}") }, out);
            },
            Value::Array(items) if items.iter().any(|item| item.is_object()) => for item in items {
                walk(item, format!("{path}[]"), out);
            },
            _ => if !path.is_empty() && !out.contains(&path) { out.push(path) },
        }
    }
    let mut out = Vec::new();
    walk(detail, String::new(), &mut out);
    out
}

/// Why a captured occurrence falls outside its producer's claim.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContractMismatch {
    /// The producer ID is not indexed.
    #[error("producer `{0}` is not indexed")]
    UnknownProducer(String),
    /// The occurrence's code is not one this producer claims.
    #[error("producer `{producer}` does not claim `{code}`")]
    UnclaimedCode {
        #[allow(missing_docs)]
        producer: String,
        #[allow(missing_docs)]
        code: String,
    },
    /// The occurrence carries a detail path the producer does not claim.
    #[error("producer `{producer}` supplied unclaimed detail `{path}`")]
    UnclaimedPath {
        #[allow(missing_docs)]
        producer: String,
        #[allow(missing_docs)]
        path: String,
    },
}

/// Validate a real producer's occurrence against its claim and return the
/// observed leaf paths, so a test can also assert which claims it proved.
pub fn check_occurrence(producer: &str, occurrence: &EventOccurrence) -> Result<Vec<String>, ContractMismatch> {
    let contract = PRODUCER_CONTRACTS.iter().find(|contract| contract.id == producer)
        .ok_or_else(|| ContractMismatch::UnknownProducer(producer.into()))?;
    let code = occurrence.facts().classification.as_str();
    if !contract.codes.contains(&code) {
        return Err(ContractMismatch::UnclaimedCode { producer: producer.into(), code: code.into() });
    }
    let observed = observed_paths(occurrence.facts().detail());
    if let Some(path) = observed.iter().find(|path| !contract.supplies.contains(&path.as_str())) {
        return Err(ContractMismatch::UnclaimedPath { producer: producer.into(), path: path.clone() });
    }
    Ok(observed)
}
