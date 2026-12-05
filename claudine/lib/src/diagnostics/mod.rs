//! Typed diagnostic selection and the retained snapshot wire contract.
//!
//! [`Diagnostic`] and [`BlockError`] identify the same typed failure in an
//! error chain. [`DiagnosticSnapshot`] preserves its historical facets for
//! persistence and wire consumers. Public reports and lifecycle handlers use
//! the finished classified occurrence supplied by [`user_events`], including
//! its original observation time and immediate cause.
//!
//! See `claudine/docs/topics/error-architecture.md` for the delivery boundary.

mod discovery;
mod error_kind;
mod facets;
mod registry;
mod restored;
mod snapshot;

/// Typed execution observations retained beside compatibility diagnostics.
pub mod user_events;

pub use discovery::{
    DiagnosticRole, EffectiveDiagnostic, MAX_SELECTION_DEPTH, as_diagnostic, next_registered_cause,
    select_effective_diagnostic,
};
pub use error_kind::code_for_error_kind;
pub use facets::{Category, Disposition, Origin, Severity};
pub(crate) use registry::markdown_state_errors;
pub use registry::{CODES, CodeSpec, code_spec};
pub use restored::RestoredDiagnostic;
pub use snapshot::{
    ClaudineDiagnostics, DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION, DiagnosticCause, DiagnosticCauseExt,
    DiagnosticSnapshot, DiagnosticSnapshotExt,
};

use std::error::Error as StdError;

use serde_json::{Map, Value};

use biscuit_terminal::errors::BlockError;

use crate::stream::badges::BadgeCategory;

/// Internal facets used for typed error selection and diagnostic snapshots.
///
/// A supertrait of [`BlockError`]: an implementor is simultaneously renderable
/// (human-facing) and classifiable (program-facing) from one typed cause. A
/// transparent wrapper delegates these facets to its meaningful cause; a layer
/// that deliberately classifies (e.g. "this stream error *is* a plan cap")
/// owns its facets and does not delegate (error-structure §6).
///
/// Public lifecycle handlers read a finished user event instead. These facets
/// retain the persisted diagnostic snapshot contract.
pub trait Diagnostic: BlockError {
    /// Coarse domain. Must equal the prefix of [`code`](Self::code).
    fn category(&self) -> Category;

    /// Dotted snapshot identity, present in [`CODES`].
    fn code(&self) -> &'static str;

    /// Generic-strategy facet — what class of response could resolve this.
    fn disposition(&self) -> Disposition;

    /// Who must remediate the error.
    fn origin(&self) -> Origin;

    /// Typed instance payload retained in the diagnostic snapshot's `detail`
    /// namespace (the same structured data the renderer captures — never a
    /// second copy). Defaults to [`Value::Null`] for errors that carry no
    /// per-instance specifics.
    fn detail(&self) -> Value {
        Value::Null
    }

    /// Operator-facing severity. Defaults to the disposition's default
    /// ([`Disposition::default_severity`]); override per code where the
    /// catalog specifies a non-default (e.g. `provider.context_pressure`).
    fn severity(&self) -> Severity {
        self.disposition().default_severity()
    }

    /// Whether this value speaks for the failure or defers to its cause.
    ///
    /// Defaults to [`DiagnosticRole::Semantic`]: owning the classification is
    /// the norm, and delegating it is the deliberate act. Override only for a
    /// wrapper whose `code`/`detail`/`status_block` all forward to an inner
    /// diagnostic.
    fn role(&self) -> DiagnosticRole {
        DiagnosticRole::Semantic
    }

    /// The next cause [`select_effective_diagnostic`] should visit.
    ///
    /// Defaults to [`Error::source`](StdError::source). Override where a
    /// wrapper holds its meaningful cause in a field `thiserror` does not
    /// expose as a source — `CompositionError`'s boxed wrappers keep `inner`
    /// off `#[source]` so `color_eyre`'s cause-chain fallback does not print
    /// the same `Display` text twice.
    fn diagnostic_source(&self) -> Option<&(dyn StdError + 'static)> {
        StdError::source(self)
    }
}

/// A `detail` object whose keys are exactly the field set the locked catalog
/// declares for `code`, every value pre-seeded to JSON `null`.
///
/// `detail()` projections call this to satisfy the registry contract
/// (error-catalog §2.5): every field a code lists must be a *present* key in
/// `err.detail`, so an absent optional projects as `null` rather than vanishing.
/// Each variant then overwrites the keys it can populate, leaving the rest
/// `null`. Returns an empty object for an unknown code (none of our mapped
/// codes are unknown, but the fallback keeps the projection total).
///
/// ## Examples
///
/// ```
/// use claudine::diagnostics::null_detail_for;
/// use serde_json::json;
///
/// let base = null_detail_for("io.read_failed");
/// assert_eq!(base, json!({ "path": null }));
/// ```
pub fn null_detail_for(code: &str) -> Value {
    let mut object = Map::new();
    if let Some(spec) = code_spec(code) {
        for &field in spec.detail {
            object.insert(field.to_string(), Value::Null);
        }
    }
    Value::Object(object)
}

/// Fold an operator [`BadgeCategory`] onto the unified [`Category`].
///
/// The ratified mapping from error-catalog §5: the badge taxonomy collapses
/// into the unified facet domain (`Billing`/`Quota`/`RateLimit` all become
/// [`Category::Cap`]; `Permission` joins [`Category::Auth`];
/// `ContextPressure` is a [`Category::Provider`] condition). This is the
/// data-level half of the "fold existing taxonomies" work; replacing the
/// in-place `BadgeCategory` *usage* with `Diagnostic` is part of the wiring
/// cascade.
pub fn category_from_badge(badge: BadgeCategory) -> Category {
    match badge {
        BadgeCategory::Auth | BadgeCategory::Permission => Category::Auth,
        BadgeCategory::Billing | BadgeCategory::Quota | BadgeCategory::RateLimit => Category::Cap,
        BadgeCategory::ContextPressure => Category::Provider,
        BadgeCategory::Config => Category::Config,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_categories_fold_per_catalog() {
        assert_eq!(category_from_badge(BadgeCategory::Auth), Category::Auth);
        assert_eq!(
            category_from_badge(BadgeCategory::Permission),
            Category::Auth
        );
        assert_eq!(category_from_badge(BadgeCategory::Billing), Category::Cap);
        assert_eq!(category_from_badge(BadgeCategory::Quota), Category::Cap);
        assert_eq!(category_from_badge(BadgeCategory::RateLimit), Category::Cap);
        assert_eq!(
            category_from_badge(BadgeCategory::ContextPressure),
            Category::Provider
        );
        assert_eq!(category_from_badge(BadgeCategory::Config), Category::Config);
    }

    #[test]
    fn folded_badge_category_is_a_registered_category() {
        // Every folded category must own at least one code in the registry,
        // so a handler keyed off the folded badge has somewhere to land.
        for badge in [
            BadgeCategory::Auth,
            BadgeCategory::Billing,
            BadgeCategory::Quota,
            BadgeCategory::RateLimit,
            BadgeCategory::ContextPressure,
            BadgeCategory::Permission,
            BadgeCategory::Config,
        ] {
            let cat = category_from_badge(badge);
            assert!(
                CODES.iter().any(|spec| spec.category == cat),
                "folded category `{}` has no codes",
                cat.as_str()
            );
        }
    }
}
