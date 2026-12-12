//! Which reported diagnostics make a composition fail, and the catalog of
//! codes a composition can report.
//!
//! A [`BlockingPolicy`] changes a command's outcome, never a diagnostic: a
//! blocked warning keeps its code, severity, and message, and the policy only
//! decides whether the command still succeeds. The `md` CLI builds one from
//! its `--deny` and `--allow` selections; the library consults it where a
//! diagnostic becomes known, so a finding of passive analysis stops the
//! document before any expression, shell, or effect runs, and a runtime
//! warning stops it before its next stage, command, or child.
//!
//! See `darkmatter/docs/cli/policy.md` for the command-line verbs.

use std::collections::BTreeSet;

use super::context::report::ComposeWarning;
use super::expression::Severity;
use crate::markdown::lists::ListErrorCode;
use crate::markdown::reference::types::ReferenceKind;

/// A missing hyperlink target, kept in the output under its recovery.
pub const MISSING_HYPERLINK_CODE: &str = "dm.reference.missing_hyperlink";
/// A missing image target, kept in the output under its recovery.
pub const MISSING_IMAGE_CODE: &str = "dm.reference.missing_image";
/// A missing transclusion target, removed from the output under its recovery.
pub const MISSING_TRANSCLUSION_CODE: &str = "dm.reference.missing_transclusion";
/// A non-object `ctx` frontmatter value replaced by the runtime context.
pub const CTX_OVERRIDE_CODE: &str = "dm.context.ctx_override";
/// An invalid `set=` assignment on a `::file` directive, skipped while its
/// valid siblings still apply.
pub const INVALID_FRONTMATTER_ASSIGNMENT_CODE: &str = "dm.transclusion.invalid_frontmatter_assignment";
/// A `::file` directive that assigns one property twice; the rightmost wins.
pub const REASSIGNED_FRONTMATTER_PROPERTY_CODE: &str = "dm.transclusion.reassigned_frontmatter_property";
/// A shell command that timed out and was replaced by an empty string.
pub const SHELL_TIMEOUT_CODE: &str = "dm.shell.timeout_recovered";

/// A malformed structured link title, read as plain text.
pub const LINK_MALFORMED_TITLE_CODE: &str = "dm.link.malformed_structured_title";
/// A leftover `key=value` link title, read as plain text.
pub const LINK_LEGACY_TITLE_CODE: &str = "dm.link.legacy_structured_title";
/// An unknown key under `style:`.
pub const STYLE_UNKNOWN_KEY_CODE: &str = "dm.style.unknown_key";
/// A deprecated key under `style:`, or a deprecated inline rule style.
pub const STYLE_DEPRECATED_CODE: &str = "dm.style.deprecated";

/// The diagnostic code of a link title's notice.
#[must_use]
pub fn link_title_code(notice: &renderable::output::link_metadata::LinkTitleNotice) -> &'static str {
    use renderable::output::link_metadata::LinkTitleNotice;
    match notice {
        LinkTitleNotice::Malformed { .. } => LINK_MALFORMED_TITLE_CODE,
        LinkTitleNotice::Legacy => LINK_LEGACY_TITLE_CODE,
    }
}

/// The diagnostic codes `md render` reports too, with what they report.
pub const RENDER_DIAGNOSTIC_CODES: &[(&str, &str)] = &[
    (LINK_MALFORMED_TITLE_CODE, "a link title that starts with `{` but is not a valid structured title"),
    (LINK_LEGACY_TITLE_CODE, "a link title in the removed `key=value` syntax"),
    (STYLE_UNKNOWN_KEY_CODE, "an unknown key under `style:`"),
    (STYLE_DEPRECATED_CODE, "a deprecated key under `style:`, or a deprecated inline rule style"),
];

/// The code of a missing reference target of `kind`, when a recovery
/// governs that kind.
pub fn missing_reference_code(kind: ReferenceKind) -> Option<&'static str> {
    match kind {
        ReferenceKind::Hyperlink => Some(MISSING_HYPERLINK_CODE),
        ReferenceKind::Image => Some(MISSING_IMAGE_CODE),
        ReferenceKind::Transclusion => Some(MISSING_TRANSCLUSION_CODE),
        _ => None,
    }
}

/// Every stable code a composition reports, with what it reports.
///
/// The `md` CLI accepts exactly these as `--deny` codes on `md compose`. A
/// new coded warning family adds its code here.
pub const COMPOSE_DIAGNOSTIC_CODES: &[(&str, &str)] = &[
    (super::expression::INCOMPATIBLE_CALL_CODE, "a call proven wrong (always an error)"),
    (super::expression::UNCERTAIN_CALL_CODE, "a call argument that might not bind"),
    (super::expression::ALWAYS_FALSE_CALL_CODE, "a predicate call that is always false"),
    (super::conditions::CONSTANT_FALSE_CONDITION_CODE, "a `when=` condition that is always false, guarding an inclusion"),
    (super::expression::INVALID_SPREAD_OPERAND_CODE, "an object spread of a value that is neither an object nor null (always an error)"),
    (super::expression::UNKNOWN_CURRENT_MEMBER_CODE, "a `current` read naming a member the document's host does not have (always an error)"),
    (super::expression::host::INCOMPLETE_ANALYSIS_CODE, "a host call the analysis cannot judge"),
    (ComposeWarning::UNDECLARED_PROPERTY_CODE, "a read of a property no schema declares"),
    (super::expression::UNDECLARED_MEMBER_CODE, "a member read the known object type does not declare"),
    (ComposeWarning::UNKNOWN_CONTEXT_VARIABLE_CODE, "a read of an unknown `ctx` group"),
    (ComposeWarning::EXPRESSION_PARSE_FAILURE_CODE, "an expression that did not parse"),
    (ComposeWarning::EXPRESSION_EVALUATION_FAILURE_CODE, "an expression that did not evaluate"),
    (ComposeWarning::GLOB_SKIPPED_SYMLINK_CODE, "a symlink a glob left out"),
    (super::RemoteFetchStats::CACHE_WARNING_CODE, "a remote cache read or write that failed"),
    (simplified_schema::SchemaAdvisory::MISSING_SIMPLIFIED_ENVELOPE_CODE, "a schema file without its `$schema` envelope"),
    (crate::markdown::schemas::SCHEMA_INVALID_TRIGGER_CODE, "a schema trigger skipped because it failed to load"),
    (MISSING_HYPERLINK_CODE, "a missing hyperlink target"),
    (MISSING_IMAGE_CODE, "a missing image target"),
    (MISSING_TRANSCLUSION_CODE, "a missing transclusion target"),
    (super::report_diagnostics::PENDING_SECTION_TARGET_CODE, "a section target that depends on a frontmatter command and cannot be checked before approval (always an error)"),
    (CTX_OVERRIDE_CODE, "a non-object `ctx` replaced by the runtime context"),
    (INVALID_FRONTMATTER_ASSIGNMENT_CODE, "an invalid `set=` assignment on a `::file` directive"),
    (REASSIGNED_FRONTMATTER_PROPERTY_CODE, "a property a `::file` directive assigns twice"),
    (SHELL_TIMEOUT_CODE, "a shell command timeout replaced by an empty string"),
    (super::report_diagnostics::TOC_LINKING_INVALID_FILTER_CODE, "a `::toc-linking` `keep=` or `filter=` pattern that does not compile"),
    (super::report_diagnostics::TOC_LINKING_INVALID_LEVEL_CODE, "a `::toc-linking` `level=` outside `h1`–`h6`"),
    (super::report_diagnostics::TOC_LINKING_INVALID_CLEANUP_CODE, "a `::toc-linking` `cleanup=` naming an unknown service"),
    (super::report_diagnostics::NORMALIZATION_LEVEL_OVERFLOW_CODE, "heading normalization skipped because it would push a heading past H6"),
    (super::report_diagnostics::TRANSCLUSION_HEADING_OVERFLOW_CODE, "a transcluded heading re-leveled past H6 and written as bold text"),
    (super::report_diagnostics::FILE_LINKS_INVALID_GLOB_CODE, "a `::file-links` glob that is invalid, leaves the file tree, or cannot be rooted"),
    (super::report_diagnostics::FILE_LINKS_INVALID_DEPTH_CODE, "a `::file-links` `--depth` that is not a non-negative integer"),
    (super::report_diagnostics::FILE_LINKS_MISSING_SOURCE_CODE, "a `::file-links` directive in a document with no source file"),
    (super::report_diagnostics::FILE_LINKS_NOT_A_DIRECTORY_CODE, "a `::file-links --dir` target that is not a directory"),
    (super::report_diagnostics::REFERENCE_FAILURE_CODE, "an inclusion target, a `::toc-linking` target chain, or a `::file-links --dir` target that does not resolve"),
    (super::report_diagnostics::TRANSCLUSION_FAILURE_CODE, "an inclusion left out because its target cannot be transcluded (a file that is not Markdown, a URL while remote execution is disabled), or a tolerated child failure of another kind"),
    (super::report_diagnostics::INPUT_READ_CODE, "an inclusion target, a `::toc-linking` target, or a `::file-links` directory that cannot be read"),
    (crate::config::load::CONFIG_NOT_SAVED_CODE, "an \"always allow\" approval that applies to this run only because it could not be saved"),
    (LINK_MALFORMED_TITLE_CODE, "a link title that starts with `{` but is not a valid structured title"),
    (LINK_LEGACY_TITLE_CODE, "a link title in the removed `key=value` syntax"),
    (super::collection_blocks::diagnostics::MALFORMED_CODE, "a malformed `::map` / `::filter` region, header, or option"),
    (super::collection_blocks::diagnostics::UNTYPED_MAP_SOURCE_CODE, "a `::map` source with no iterable declaration"),
    (super::collection_blocks::diagnostics::UNTYPED_FILTER_SOURCE_CODE, "a `::filter` source with no iterable declaration"),
    (super::collection_blocks::diagnostics::INVALID_SOURCE_CODE, "a `::map` / `::filter` source that is known not to be iterable"),
    (super::collection_blocks::diagnostics::INVALID_CALLBACK_CODE, "a callback that does not parse or binds a protected name"),
    (super::collection_blocks::diagnostics::PATTERN_MISMATCH_CODE, "a callback pattern that cannot bind its input or result"),
    (super::collection_blocks::diagnostics::INVALID_SORT_KEY_CODE, "a `sort=` key that is not a number or a string"),
    (super::collection_blocks::diagnostics::CALLBACK_FAILED_CODE, "a `::map` / `::filter` callback that failed"),
    (super::collection_blocks::diagnostics::VISIT_LIMIT_CODE, "a collection iteration that exceeded the visit limit"),
    (super::collection_blocks::diagnostics::EXPANSION_LIMIT_CODE, "a collection expansion that exceeded the byte limit"),
    (simplified_schema::SCHEMA_NEAR_MISS_KEY_CODE, "a key an open object accepts as data that closely resembles a declared field"),
    (ListErrorCode::InvalidRoot.as_str(), "a list root with an unknown key, or a missing, null, or wrong-shaped rows property (always an error)"),
    (ListErrorCode::InvalidDeclaration.as_str(), "a malformed list template or schema declaration, or an unresolved schema reference (always an error)"),
    (ListErrorCode::InvalidRow.as_str(), "a list row of the wrong type (always an error)"),
    (ListErrorCode::InvalidName.as_str(), "a list row with a missing, blank, or non-string name (always an error)"),
    (ListErrorCode::ReservedField.as_str(), "a reserved key authored in a list row or template (always an error)"),
    (ListErrorCode::Requirement.as_str(), "a caller input that does not satisfy a list's requirements (always an error)"),
    (ListErrorCode::State.as_str(), "a finished list row that does not satisfy `$state` (always an error)"),
    (ListErrorCode::TemplateShell.as_str(), "authored shell expansion in a list template (always an error)"),
    (ListErrorCode::TemplateExpression.as_str(), "a list template expression that failed (always an error)"),
    (ListErrorCode::Cycle.as_str(), "a list that reads itself through `load_data` (always an error)"),
    (ListErrorCode::Depth.as_str(), "a chain of nested list reads deeper than the nesting limit (always an error)"),
    (crate::findings::EMPTY_BODY_CODE, "a composed body that is proven empty"),
    (crate::findings::NOT_CHECKED_CODE, "a check that could not run, with the finding that blocked it (always info)"),
];

/// Which reported diagnostics block a composition.
///
/// The empty policy (the default) blocks nothing beyond the errors that
/// already fail a document.
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::compose::policy::{BlockingPolicy, SHELL_TIMEOUT_CODE};
/// use darkmatter::markdown::compose::expression::Severity;
///
/// // `--deny all --allow shell-timeout`
/// let policy = BlockingPolicy::default().deny_all().exempt_code(SHELL_TIMEOUT_CODE);
/// assert!(policy.blocks(None, Severity::Warning));
/// assert!(!policy.blocks(Some(SHELL_TIMEOUT_CODE), Severity::Warning));
/// assert!(!policy.blocks(None, Severity::Info));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockingPolicy {
    deny_all: bool,
    denied: BTreeSet<String>,
    exempt: BTreeSet<String>,
}

impl BlockingPolicy {
    /// Every reported warning and error blocks, except an exempt code.
    #[must_use]
    pub fn deny_all(mut self) -> Self {
        self.deny_all = true;
        self
    }

    /// A diagnostic with `code` blocks, whatever else the policy says.
    #[must_use]
    pub fn deny_code(mut self, code: impl Into<String>) -> Self {
        self.denied.insert(code.into());
        self
    }

    /// A diagnostic with `code` does not block under [`Self::deny_all`]: the
    /// code reports a recovery the caller selected by name.
    #[must_use]
    pub fn exempt_code(mut self, code: impl Into<String>) -> Self {
        self.exempt.insert(code.into());
        self
    }

    /// `true` when the policy blocks nothing.
    pub fn is_empty(&self) -> bool {
        !self.deny_all && self.denied.is_empty()
    }

    /// Whether a diagnostic available only by `code` and `severity` blocks. An
    /// informational diagnostic never does; an uncoded one blocks only under
    /// [`Self::deny_all`].
    pub fn blocks(&self, code: Option<&str>, severity: Severity) -> bool {
        if severity == Severity::Info {
            return false;
        }
        match code {
            Some(code) if self.denied.contains(code) || crate::user_events::migration::replacement(code)
                .is_some_and(|replacement| replacement.classifications.iter().any(|code| self.denied.contains(*code))) => true,
            Some(code) if self.exempt.contains(code) => false,
            _ => self.deny_all,
        }
    }

    /// Apply the exact observed classification and any producer code used by
    /// named policies. A routine notice has no observed classification.
    pub fn blocks_classified(&self, producer_code: Option<&str>, classification: Option<&str>, severity: Severity) -> bool {
        if severity == Severity::Info { return false; }
        let matches = |codes: &BTreeSet<String>| [producer_code, classification].into_iter().flatten().any(|code| codes.contains(code));
        matches(&self.denied) || (self.deny_all && !matches(&self.exempt))
    }

    /// Whether `warning` blocks: its shared diagnostic's severity when it
    /// carries one, else a warning.
    pub fn blocks_warning(&self, warning: &ComposeWarning) -> bool {
        let record = super::report_diagnostics::warning_diagnostic(warning);
        let classification = record.event.occurrence().map(|event| event.facts().classification.as_str());
        self.blocks_classified(warning.code.as_deref(), classification, record.severity)
    }

    /// The warnings of `warnings` that block, in order.
    pub fn blocking<'w>(&self, warnings: &'w [ComposeWarning]) -> Vec<&'w ComposeWarning> {
        if self.is_empty() {
            return Vec::new();
        }
        warnings.iter().filter(|warning| self.blocks_warning(warning)).collect()
    }

    /// A stable encoding of the policy, for option identity.
    pub(crate) fn identity(&self) -> String {
        let join = |codes: &BTreeSet<String>| codes.iter().map(String::as_str).collect::<Vec<_>>().join(",");
        format!("{}|{}|{}", self.deny_all, join(&self.denied), join(&self.exempt))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_specific_denial_blocks_and_an_exemption_holds_only_under_deny_all() {
        let denied = BlockingPolicy::default().deny_code(SHELL_TIMEOUT_CODE);
        assert!(denied.blocks(Some(SHELL_TIMEOUT_CODE), Severity::Warning));
        assert!(!denied.blocks(Some(CTX_OVERRIDE_CODE), Severity::Warning));
        assert!(!denied.blocks(None, Severity::Warning));

        let all = BlockingPolicy::default().deny_all().exempt_code(CTX_OVERRIDE_CODE);
        assert!(all.blocks(Some(SHELL_TIMEOUT_CODE), Severity::Warning));
        assert!(all.blocks(Some(SHELL_TIMEOUT_CODE), Severity::Error));
        assert!(!all.blocks(Some(CTX_OVERRIDE_CODE), Severity::Warning));
        assert!(!all.blocks(Some(SHELL_TIMEOUT_CODE), Severity::Info));
    }

    #[test]
    fn the_default_policy_blocks_nothing() {
        let policy = BlockingPolicy::default();
        assert!(policy.is_empty());
        assert!(!policy.blocks(Some(SHELL_TIMEOUT_CODE), Severity::Error));
        assert!(policy.blocking(&[ComposeWarning::new("stage", "message")]).is_empty());
    }

    #[test]
    fn a_raw_warning_cannot_borrow_a_routine_producers_identity() {
        for mut warning in [
            ComposeWarning::new("context", "unclassified warning"),
            ComposeWarning::new("shell_expansion", "unclassified warning"),
            ComposeWarning::new("other", "unclassified warning"),
        ] {
            if warning.stage == "other" { warning.code = Some(ComposeWarning::GLOB_SKIPPED_SYMLINK_CODE.into()); }
            let record = super::super::report_diagnostics::warning_diagnostic(&warning);
            assert_eq!(record.event.occurrence().unwrap().facts().classification.as_str(), "internal/bug");
            assert!(BlockingPolicy::default().deny_code("internal/bug").blocks_warning(&warning));
        }
    }

    #[test]
    fn the_catalog_lists_each_code_once() {
        let mut codes: Vec<&str> = COMPOSE_DIAGNOSTIC_CODES.iter().map(|(code, _)| *code).collect();
        let count = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), count);
        // A code added after the switch to classifications is its classification.
        assert!(codes.iter().all(|code| code.starts_with("dm.")
            || crate::user_events::catalog::ACTIVE_CLASSIFICATIONS.contains(code)));
    }

    #[test]
    fn the_catalog_names_every_list_code() {
        for (code, summary) in crate::markdown::lists::LIST_DIAGNOSTIC_CODES {
            let registered = COMPOSE_DIAGNOSTIC_CODES.iter().find(|(registered, _)| *registered == code);
            assert_eq!(registered.map(|(_, what)| *what), Some(format!("{summary} (always an error)").as_str()), "{code}");
        }
    }

    /// Every warning a composition reports under its own code is nameable by
    /// `--deny`: the advisories this catalog's findings report join it.
    #[test]
    fn the_catalog_names_the_reported_advisory_warnings() {
        for code in [
            simplified_schema::SCHEMA_NEAR_MISS_KEY_CODE,
            crate::findings::EMPTY_BODY_CODE,
            MISSING_TRANSCLUSION_CODE,
        ] {
            assert!(
                COMPOSE_DIAGNOSTIC_CODES.iter().any(|(registered, _)| *registered == code),
                "`{code}` is reported as a warning but `--deny` cannot name it"
            );
        }
    }
}
