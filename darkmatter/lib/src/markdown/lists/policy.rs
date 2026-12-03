//! How a list kind classifies row keys: which keys no author may write, which
//! a host executes (kept in the row, left out of the `$state` view), and
//! which only a runner supplies.
//!
//! The built-in `kind: list` reserves only the generated keys. A host list
//! kind adds its registered `list-rendering` classification
//! ([`ListRendering`]); the generated keys stay reserved for it too.

use std::collections::BTreeSet;

use serde_json::{Map, Value};
use simplified_schema::member_envelope::ListRendering;

use super::error::ListReason;
use super::ids::is_generated_key;

/// The row-key classification of one list kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowKeyPolicy {
    rows_property: String,
    execution: BTreeSet<String>,
    reserved: BTreeSet<String>,
    execution_only: BTreeSet<String>,
    reserved_template: BTreeSet<String>,
}

/// The rows property of the built-in `kind: list`.
pub const BUILTIN_ROWS_PROPERTY: &str = "list";

#[allow(missing_docs)]
impl RowKeyPolicy {
    /// The built-in `kind: list` policy: rows under `list`, only the
    /// generated keys reserved.
    #[must_use]
    pub fn builtin() -> Self {
        Self {
            rows_property: BUILTIN_ROWS_PROPERTY.to_string(),
            execution: BTreeSet::new(),
            reserved: BTreeSet::new(),
            execution_only: BTreeSet::new(),
            reserved_template: BTreeSet::new(),
        }
    }

    /// The policy a host registered for its list kind.
    #[must_use]
    pub fn from_rendering(rendering: &ListRendering) -> Self {
        let set = |keys: &[String]| keys.iter().cloned().collect::<BTreeSet<_>>();
        Self {
            rows_property: rendering.rows_property.clone(),
            execution: set(&rendering.execution_keys),
            reserved: set(&rendering.reserved_keys),
            execution_only: set(&rendering.execution_only_keys),
            reserved_template: set(&rendering.reserved_template_keys),
        }
    }

    #[must_use]
    pub fn rows_property(&self) -> &str {
        &self.rows_property
    }

    /// Why a row may not author `key`; `None` when it may.
    #[must_use]
    pub fn row_key_refusal(&self, key: &str) -> Option<ListReason> {
        if is_generated_key(key) {
            Some(ListReason::Generated)
        } else if self.reserved.contains(key) {
            Some(ListReason::Reserved)
        } else {
            None
        }
    }

    /// Why a template may not supply `key`; `None` when it may. A template
    /// cannot write a key a row cannot, nor a reserved template key.
    #[must_use]
    pub fn template_key_refusal(&self, key: &str) -> Option<ListReason> {
        self.row_key_refusal(key)
            .or_else(|| self.reserved_template.contains(key).then_some(ListReason::Reserved))
    }

    /// Whether the host executes `key`: it stays in the rendered row and is
    /// left out of the `$state` view.
    #[must_use]
    pub fn is_execution_key(&self, key: &str) -> bool {
        self.execution.contains(key)
    }

    /// Whether only the host's runner supplies `key`.
    #[must_use]
    pub fn is_execution_only(&self, key: &str) -> bool {
        self.execution_only.contains(key)
    }

    /// The keys a host executes.
    pub fn execution_keys(&self) -> impl Iterator<Item = &str> {
        self.execution.iter().map(String::as_str)
    }

    /// `row` as `$state` judges it: every key except the execution keys.
    #[must_use]
    pub fn state_view(&self, row: &Map<String, Value>) -> Map<String, Value> {
        row.iter()
            .filter(|(key, _)| !self.is_execution_key(key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }
}
