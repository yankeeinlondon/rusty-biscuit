//! Authored lists: YAML documents whose rows Darkmatter renders (`kind:
//! list`, or a host's registered list kind), and the typed `dm.list.*`
//! failures they report.
//!
//! A list is read in three steps, each its own module: its structure
//! ([`declaration`]: rows, `template`, `$state`, caller requirements, and
//! the row-key [`policy`] of its kind), its preparation for one caller, and
//! its rendering into rows ([`render`]), whose generated fields come from
//! [`ids`]. Without rendering, [`shape`] types the rows a declaration
//! can produce, for a passive call check. The [`authority`] an evaluation path carries knows the
//! registrations that declare host list kinds and the lists it is rendering.
//!
//! User documentation: `darkmatter/docs/topics/loading-data.md`.

pub mod reference;
pub mod authority;
pub mod declaration;
pub mod error;
pub mod ids;
pub mod policy;
pub mod render;
pub mod shape;
mod site;

pub use authority::{IsolatedKeys, ListAuthority, ListHosts, MAX_ACTIVE_LISTS};
pub use declaration::{ListDeclaration, ListKind, ListParts, ListSource, misplaced_rows_key, structural_findings};
pub use error::{
    LIST_CATEGORY, LIST_DIAGNOSTIC_CODES, ListDetailField, ListDetailType, ListError, ListErrorCode, ListReason,
};
pub use ids::{GENERATED_KEYS, RowMetadata, allocate_ids, allocate_row_metadata, dasherize};
pub use policy::RowKeyPolicy;
pub use shape::{ListFacts, row_shape, rows_shape};
pub use render::{
    FieldOrigin, ListCaller, ListFailure, OriginKind, PreparedList, RecoveredList, RenderOptions, RenderedList, RenderedRow,
};

/// The registered keys a row or template explicitly supplies, including null
/// values. Prefer authored key order and append new keys in mapping order.
pub fn present_keys<'a>(
    mapping: &'a serde_json::Map<String, serde_json::Value>,
    authored_order: &[String],
    registered: &[&str],
) -> Vec<&'a str> {
    authored_order.iter().filter_map(|key| mapping.get_key_value(key).map(|(key, _)| key))
        .chain(mapping.keys().filter(|key| !authored_order.contains(key)))
        .map(String::as_str)
        .filter(|key| registered.contains(key))
        .collect()
}

#[cfg(test)]
mod tests;
