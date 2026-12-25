//! The unknown-`current`-member check: a dotted read of the lazy `current`
//! root whose first member the selected catalog does not have, so evaluating
//! it fails with [`ExpressionError::ReservedRootPathUnknown`].
//!
//! Membership is the lazy root's own rule
//! ([`unknown_current_member`]), judged under the catalog the site's
//! declared types carry ([`DeclaredTypes::global_catalog`](super::DeclaredTypes::global_catalog)):
//! the selected host's, else Darkmatter's built-in members alone. Only a
//! dotted variable path is checked, parenthesized or not; a member or bracket
//! step on bare `current` (`(current).x`, `current['x']`) reads the key
//! listing's `null` placeholder and never fails, so it is never reported.
//!
//! The walk is static and passive: every branch and callback body is
//! checked, nothing is evaluated.

use simplified_schema::expression::ast::{SpannedExpr, SpannedExprKind};

use super::ExpressionError;
use super::diagnostics::{ExpressionDiagnostic, Severity, UNKNOWN_CURRENT_MEMBER_CODE};
use super::member_check::spanned_nodes;
use super::scope::TypeScope;
use crate::markdown::compose::context::current::unknown_current_member;
use crate::markdown::schemas::catalog::GlobalCatalog;
use crate::markdown::span::SourceSpan;

/// One dotted `current` read naming a member the selected catalog lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentMemberFinding {
    /// The whole dotted path as the evaluator would read it
    /// (`current.ctx.cwd`).
    pub path: String,
    /// The unknown first member (`ctx`).
    pub member: String,
    /// The member name's byte span in the parsed text when the text proves
    /// it, else the whole read's.
    pub span: SourceSpan,
}

impl CurrentMemberFinding {
    /// The message composition reports when it evaluates the read.
    pub fn message(&self) -> String {
        ExpressionError::ReservedRootPathUnknown { root: "current", path: self.path.clone() }.to_string()
    }

    /// The finding as an error ([`UNKNOWN_CURRENT_MEMBER_CODE`]).
    pub fn diagnostic(&self) -> ExpressionDiagnostic {
        ExpressionDiagnostic {
            code: UNKNOWN_CURRENT_MEMBER_CODE,
            severity: Severity::Error,
            message: self.message(),
            span: self.span.clone(),
            expected_type: None,
            actual_type: None,
            argument: None,
        }
    }
}

/// Every dotted `current` read of `expr`, in every branch and callback body,
/// whose first member `catalog` does not have, ordered by span. `text` is the
/// exact text `expr` was parsed from.
pub fn unknown_current_member_findings(
    expr: &SpannedExpr,
    text: &str,
    catalog: Option<&GlobalCatalog>,
) -> Vec<CurrentMemberFinding> {
    let mut findings: Vec<CurrentMemberFinding> = spanned_nodes(expr)
        .into_iter()
        .filter_map(|node| {
            let SpannedExprKind::Variable(path) = &node.kind else {
                return None;
            };
            let member = unknown_current_member(path, catalog)?;
            // The first member follows `current.` directly.
            let start = node.span.start + "current.".len();
            let precise = start..start + member.len();
            let span = match text.get(precise.clone()) == Some(member) {
                true => precise,
                false => node.span.clone(),
            };
            Some(CurrentMemberFinding { path: path.clone(), member: member.to_string(), span })
        })
        .collect();
    findings.sort_by_key(|finding| finding.span.start);
    findings
}

/// [`unknown_current_member_findings`] as diagnostics, under the catalog
/// `site`'s declared types carry.
pub fn unknown_current_member_diagnostics(expr: &SpannedExpr, text: &str, site: &TypeScope<'_>) -> Vec<ExpressionDiagnostic> {
    unknown_current_member_findings(expr, text, site.declared().global_catalog())
        .iter()
        .map(CurrentMemberFinding::diagnostic)
        .collect()
}

/// The authored path (`current.claudine_pidd`) of the unknown `current`
/// member an evaluation failed on, wherever `error`'s chain carries it.
///
/// This is the one lookup every report, lifecycle envelope, and wrapper uses
/// to give that failure its own code and `path`: it walks the source chain
/// and, at each link, reads the typed Darkmatter errors that hold an
/// [`ExpressionError`] (an interpolation, a `::block`/`when=` condition, a
/// transclusion condition, a `::map`/`::filter` callback, a lifecycle
/// evaluation), so a wrapper that hides its cause from `source()` still
/// counts. A host with typed wrappers of its own checks them beside
/// [`unknown_current_member_at`].
///
/// ## Returns
///
/// `None` when no link of the chain is such a read.
pub fn unknown_current_member_in<'e>(error: &'e (dyn std::error::Error + 'static)) -> Option<&'e str> {
    let mut current = Some(error);
    while let Some(link) = current {
        if let Some(path) = unknown_current_member_at(link) {
            return Some(path);
        }
        current = link.source();
    }
    None
}

/// [`unknown_current_member_in`] for one link of a chain, without following
/// its source.
pub fn unknown_current_member_at<'e>(link: &'e (dyn std::error::Error + 'static)) -> Option<&'e str> {
    use crate::lifecycle::{LifecycleCause, LifecycleExprError};
    use crate::markdown::MarkdownError;
    use crate::markdown::compose::TransclusionError;
    use crate::markdown::compose::collection_blocks::{CollectionError, IterationFailure};
    use crate::markdown::compose::conditions::ConditionError;
    use crate::markdown::compose::page_blocks::PageBlockError;

    fn downcast<'e, T: std::error::Error + 'static>(link: &'e (dyn std::error::Error + 'static)) -> Option<&'e T> {
        link.downcast_ref::<T>().or_else(|| link.downcast_ref::<Box<T>>().map(AsRef::as_ref))
    }
    fn expression(error: &ExpressionError) -> Option<&str> {
        match error.without_callbacks() {
            ExpressionError::ReservedRootPathUnknown { path, .. } => Some(path),
            _ => None,
        }
    }
    fn condition(error: &ConditionError) -> Option<&str> {
        match error {
            ConditionError::Eval { cause, .. } => expression(cause),
            ConditionError::Parse { .. } => None,
        }
    }
    fn page_block(error: &PageBlockError) -> Option<&str> {
        match error {
            PageBlockError::Condition(inner) => condition(inner),
            _ => None,
        }
    }
    fn transclusion(error: &TransclusionError) -> Option<&str> {
        match error.without_site() {
            TransclusionError::ConditionEval { cause, .. } => expression(cause),
            _ => None,
        }
    }
    fn collection(error: &CollectionError) -> Option<&str> {
        match error {
            CollectionError::CallbackFailed { cause, .. } => expression(cause),
            _ => None,
        }
    }
    fn markdown(error: &MarkdownError) -> Option<&str> {
        match error.without_iteration() {
            MarkdownError::Interpolation { cause, .. } => expression(cause),
            MarkdownError::PageBlock(inner) => page_block(inner),
            MarkdownError::Transclusion(inner) => transclusion(inner),
            MarkdownError::Collection(inner) => collection(inner),
            _ => None,
        }
    }
    fn lifecycle(error: &LifecycleExprError) -> Option<&str> {
        match error {
            LifecycleExprError::Evaluate(inner) => expression(inner),
            LifecycleExprError::Compose(inner) => markdown(inner),
            LifecycleExprError::Prose(_) | LifecycleExprError::Rule { .. } | LifecycleExprError::Context(_) => None,
        }
    }

    if let Some(error) = downcast::<ExpressionError>(link) {
        return expression(error);
    }
    if let Some(error) = downcast::<MarkdownError>(link) {
        return markdown(error);
    }
    if let Some(error) = downcast::<LifecycleCause>(link) {
        return lifecycle(error.error());
    }
    if let Some(error) = downcast::<LifecycleExprError>(link) {
        return lifecycle(error);
    }
    if let Some(error) = downcast::<TransclusionError>(link) {
        return transclusion(error);
    }
    if let Some(error) = downcast::<CollectionError>(link) {
        return collection(error);
    }
    if let Some(error) = downcast::<PageBlockError>(link) {
        return page_block(error);
    }
    if let Some(error) = downcast::<ConditionError>(link) {
        return condition(error);
    }
    downcast::<IterationFailure>(link).and_then(|failure| markdown(&failure.error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::expression::parse_spanned;

    fn findings(source: &str, catalog: Option<&GlobalCatalog>) -> Vec<(String, String)> {
        let expr = parse_spanned(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        unknown_current_member_findings(&expr, source, catalog)
            .into_iter()
            .map(|finding| (finding.member, source[finding.span].to_string()))
            .collect()
    }

    #[test]
    fn a_dotted_unknown_member_is_ranged_on_its_name_in_every_branch() {
        let source = "x ? current.nope : map(xs, i => (current.ctx.cwd))";
        assert_eq!(
            findings(source, None),
            [("nope".to_string(), "nope".to_string()), ("ctx".to_string(), "ctx".to_string())],
        );
    }

    #[test]
    fn known_members_bare_current_and_placeholder_selectors_are_clean() {
        for source in [
            "current",
            "keys(current)",
            "current.branch",
            "current.branch.anything",
            "(current.today)",
            "current['nope']",
            "(current).nope",
            "fm.current.nope",
            "ctx.nope",
            "currently.nope",
        ] {
            assert!(findings(source, None).is_empty(), "{source}");
        }
    }

    #[test]
    fn an_extension_member_is_known_only_under_its_catalog() {
        let pid = crate::markdown::compose::context::current::test_support::pid_catalog();
        assert_eq!(findings("current.claudine_pid", None), [("claudine_pid".to_string(), "claudine_pid".to_string())]);
        assert!(findings("current.claudine_pid + current.agent_pid", Some(&pid)).is_empty());
        assert_eq!(findings("current.claudine_pidd", Some(&pid)), [("claudine_pidd".to_string(), "claudine_pidd".to_string())]);
    }
}
