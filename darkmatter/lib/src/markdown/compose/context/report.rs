//! Compose execution report (`ComposeReport`), source mapping (`SourceRange`),
//! and non-fatal `ComposeWarning`.

use super::super::cache::CacheStats;
use super::super::perf::ComposePerfReport;
use crate::markdown::normalize::NormalizationReport;
use simplified_schema::SchemaAdvisory;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Report of changes made during compose execution.
///
/// Contains counts of changes made by each stage and any warnings
/// generated during processing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComposeReport {
    /// The document this report's own warnings are about, stamped on each as
    /// it is added; `None` for input with no named origin.
    pub(crate) document: Option<PathBuf>,

    /// Number of frontmatter interpolation expressions resolved.
    pub frontmatter_interpolations_applied: usize,

    /// Number of frontmatter shell expansions applied.
    pub frontmatter_shell_expansions_applied: usize,

    /// Number of text replacements applied.
    pub replacements_applied: usize,

    /// Number of interpolations resolved.
    pub interpolations_applied: usize,

    /// Number of toc-linking directives expanded.
    pub toc_links_generated: usize,

    /// Number of shell expansions applied.
    pub shell_expansions_applied: usize,

    /// Number of shell blocks applied.
    pub shell_blocks_applied: usize,

    /// Number of shell approvals used.
    pub shell_approvals_used: usize,

    /// Whether the cleanup stage modified the content.
    pub cleanup_changed: bool,

    /// Normalization report if normalization was performed.
    pub normalization_report: Option<NormalizationReport>,

    /// Number of page blocks that evaluated to true and were rendered.
    pub page_blocks_rendered: usize,

    /// Number of page blocks that evaluated to false and were skipped.
    pub page_blocks_skipped: usize,

    /// The top-level `::block` regions of this document's body whose condition
    /// evaluated false, in document order. Child reports keep their own
    /// exclusions.
    pub excluded_blocks: Vec<crate::findings::ExcludedBlock>,

    /// The structural stage proved all of the authored body was excluded.
    pub(crate) all_body_blocks_excluded: bool,

    /// Nonblank document sections can explain an empty result independently of
    /// the body between them. Like block exclusions, this is document-local.
    pub(crate) has_body_sections: bool,

    /// Number of transclusions applied.
    pub transclusions_applied: usize,

    /// Number of transclusions skipped (conditions/invalid ignored).
    pub transclusions_skipped: usize,

    /// Skipped transclusions whose contribution was unavailable. A false
    /// condition or a completed empty file listing contributes nothing.
    pub transclusions_unread: usize,

    /// Number of local links resolved to absolute paths.
    pub link_resolves_applied: usize,

    /// Number of absolute paths normalized to portable forms.
    pub link_normalizations_applied: usize,

    /// Maximum recursive transclusion depth observed.
    pub max_transclusion_depth: usize,

    /// Warnings generated during compose (non-fatal issues).
    ///
    /// Add through [`Self::add_warning`] so a repeated issue collapses.
    pub warnings: Vec<ComposeWarning>,

    /// Where each coded issue in `warnings` first appears, so `add_warning`
    /// checks membership in O(1) instead of scanning `warnings`.
    warning_index: WarningIndex,

    /// Cache statistics from this compose run.
    pub cache_stats: Option<CacheStats>,

    /// Performance timings when `ComposeOptions::perf_enabled` is `true`.
    pub perf: Option<ComposePerfReport>,

    /// Source map tracking which byte ranges came from transcluded files.
    pub source_map: Vec<SourceRange>,

    /// Remote-fetch statistics from this compose run.
    pub remote_fetch_stats: Option<super::super::remote_fetch::RemoteFetchStats>,

    /// The files and URLs the command's expressions read, deduplicated and in
    /// lexical order: canonical local paths as portable text, and normalized
    /// URLs. It covers every pass that shared the command's data runtime (a
    /// reference check included), and a read that failed after resolving.
    pub read_set: Vec<String>,

    /// Top-level frontmatter keys intentionally deferred from compose-time
    /// resolution (via `ComposeOptions::with_exclude_keys`). Their values
    /// survive raw in `effective_frontmatter` for caller-owned event-time
    /// interpolation. Lets callers distinguish "raw because deferred" from
    /// "raw because composition failed". Empty when no keys were deferred.
    pub deferred_frontmatter_keys: std::collections::HashSet<String>,

    /// The files bound to this document's effective frontmatter, keyed from
    /// its root: each leaf the schema selected as a file, with the entry it
    /// selected and the context that selected it. The leaf's text in the
    /// frontmatter is the file's spelling. Never merged from a child report.
    pub file_values: super::super::FileValueBindings,

    /// The authored section targets still waiting on command output in an
    /// early reference or approval walk. Never merged from a child report.
    pub(crate) pending_sections: Vec<super::super::frontmatter_interpolation::PendingSectionTarget>,

    /// The guarded inclusion targets approval discovery may pass over when
    /// they name nothing (see [`ExcusedTarget`]). Never merged from a child
    /// report.
    pub(crate) excused_targets: Vec<ExcusedTarget>,

    /// The effective frontmatter keys a child of this early walk inherits
    /// before their command output is available.
    pub(crate) pending_shell_outputs: Option<HashSet<String>>,

    /// Which bytes of the composed body are data, when the compose ended
    /// before the transclusion directive parse (an inline-pre-only compose,
    /// such as preflight discovery). A caller that scans that body for
    /// instructions must skip them; a directive's setters take the files
    /// of the bound runs it records ([`DataRanges::bound_at`]). Never merged
    /// from a child report.
    ///
    /// [`DataRanges::bound_at`]: crate::markdown::compose::body_origin::DataRanges::bound_at
    pub(crate) body_data: Option<crate::markdown::compose::body_origin::DataRanges>,

    /// Where each byte of the composed body came from, under the same
    /// condition as [`Self::body_data`]: reference analysis projects its
    /// prepared-body records through it. `None` when the document has no map.
    /// Never merged from a child report.
    pub(crate) body_origin: Option<crate::markdown::compose::body_origin::BodyOrigin>,

    /// The keys of this document's state its children never inherit
    /// ([`PreparedSchemas::isolated_keys_for`](crate::markdown::compose::schema_validation::PreparedSchemas::isolated_keys_for)),
    /// for the root document and under the same condition as
    /// [`Self::body_data`]: pre-flight discovery and reference analysis
    /// derive each child's inputs with them. Never merged from a child
    /// report.
    pub(crate) isolated_keys: Option<std::sync::Arc<std::collections::BTreeSet<String>>>,

    /// The source of each frontmatter value this document did not write
    /// ([`Self::value_winners`]). Never merged from a child report.
    pub(crate) value_winners: std::sync::Arc<crate::markdown::compose::ValueSources>,

    /// The repeated copies of the composed body ([`Self::body_data`]'s
    /// counterpart for `::map` / `::filter`), and the body before any stage
    /// rewrote it. Read by pre-flight discovery to attribute a directive to
    /// the authored site and original item it was repeated for. Never merged
    /// from a child report.
    pub(crate) body_sites: crate::markdown::compose::body_origin::BodySites,

    /// Reads of roots unknown when they were evaluated (spec Requirement 4).
    /// Frontmatter pass 1 runs before the final state and schema exist, so
    /// these are candidates, not warnings: each document's pipeline
    /// reconciles its own before its report is merged into a parent, so a
    /// merged child report carries none.
    pub(crate) unknown_root_candidates: UnknownRootCandidates,

    /// How many leading [`Self::warnings`] this document's passive call
    /// check reported. Read only by pre-flight discovery, whose lenient
    /// pass reports other warnings the compose pass would not. Never merged
    /// from a child report.
    pub(crate) passive_warnings: usize,

    /// The undeclared-member candidates this document's passive call check
    /// found, joined with the selectors its evaluator reaches
    /// ([`member_sites`](crate::markdown::compose::member_sites)). Per
    /// document: never merged from a child report, whose member warnings
    /// merge as warnings.
    pub(crate) member_candidates: std::sync::Arc<crate::markdown::compose::member_sites::MemberCandidates>,

    /// The call advisories this document's passive call check found inside
    /// a guarded inclusion target, keyed by where the target token starts in
    /// the authored body. A guard can leave the target unread, so each is
    /// reported only when its target is reached
    /// ([`Self::deliver_held_advisories`]). Never merged from a child report.
    pub(crate) held_advisories: HeldAdvisories,

    /// The authored `when=` conditions this document already reported as
    /// always false. Never merged from a child report: a child's conditions
    /// are in another document, and each composition of it reports its own.
    constant_false_conditions: ReportedConditions,
}

/// One guarded inclusion target approval discovery excuses: the walk passes
/// over the inclusion at `site` whose complete target is `target` when that
/// target cannot be established, instead of failing.
///
/// It is recorded for a target the body passes left as written (a whole
/// value that is null or empty, a read of a collection local the pass has
/// not bound, an evaluation that fails for an excusable typed cause, or a
/// read waiting on a command), and for a rendered template one of whose
/// segments was null or empty, which may leave no usable path or URL
/// (`{{ dir }}/notes.md` with a null `dir`). Reading an absent property
/// records nothing by itself: it is judged by the value it yields. A
/// rendered target that resolves is walked like any other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExcusedTarget {
    /// Where the target token starts in the authored body; `None` for a
    /// token the authored inclusion index does not place.
    pub(crate) site: Option<usize>,
    /// The complete target as the directive parser decodes it (quotes and
    /// escapes removed).
    pub(crate) target: String,
}

impl ExcusedTarget {
    /// Whether this excuses the inclusion whose authored target token is
    /// `site` and whose decoded target is `target`.
    pub(crate) fn excuses(&self, site: Option<&std::ops::Range<usize>>, target: &str) -> bool {
        self.target == target && self.site.is_none_or(|start| site.is_some_and(|site| site.start == start))
    }
}

/// Warnings held back until the guarded target holding them is reached (see
/// [`ComposeReport::held_advisories`]). Bookkeeping only: report equality
/// ignores it.
#[derive(Debug, Clone, Default)]
pub(crate) struct HeldAdvisories(std::collections::BTreeMap<usize, Vec<ComposeWarning>>);

impl HeldAdvisories {
    pub(crate) fn new(held: std::collections::BTreeMap<usize, Vec<ComposeWarning>>) -> Self {
        Self(held)
    }

    /// Takes the advisories held for the guarded target whose token starts at
    /// `authored` in the authored body; empty once taken.
    pub(crate) fn take(&mut self, authored: usize) -> Vec<ComposeWarning> {
        self.0.remove(&authored).unwrap_or_default()
    }
}

impl PartialEq for HeldAdvisories {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Authored condition ranges in a document's loaded text (its body text when
/// it has none). Bookkeeping only: report equality ignores it.
#[derive(Debug, Clone, Default)]
struct ReportedConditions(HashSet<std::ops::Range<usize>>);

impl PartialEq for ReportedConditions {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// First-read undeclared-property candidates in read order, one per root.
///
/// The root set is private to this type so it cannot drift from the list.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct UnknownRootCandidates {
    list: Vec<UnknownRootCandidate>,
    roots: HashSet<String>,
}

impl UnknownRootCandidates {
    pub(crate) fn len(&self) -> usize {
        self.list.len()
    }

    /// Every candidate, in first-read order.
    pub(crate) fn as_slice(&self) -> &[UnknownRootCandidate] {
        &self.list
    }

    /// Removes every candidate, in first-read order.
    pub(crate) fn take(&mut self) -> Vec<UnknownRootCandidate> {
        self.roots.clear();
        std::mem::take(&mut self.list)
    }

    /// Rewrites the locus of each candidate recorded at or after `start`.
    /// Only the locus is exposed, so a root can never change under the set.
    pub(crate) fn relocate_from(&mut self, start: usize, relocate: impl Fn(&CandidateLocus) -> CandidateLocus) {
        for candidate in &mut self.list[start..] {
            candidate.locus = relocate(&candidate.locus);
        }
    }

    fn contains(&self, root: &str) -> bool {
        note_identity_work();
        self.roots.contains(root)
    }

    /// Appends `candidate` unless its root is already recorded.
    fn push_first(&mut self, candidate: UnknownRootCandidate) {
        if !self.contains(&candidate.root) {
            self.roots.insert(candidate.root.clone());
            self.list.push(candidate);
        }
    }
}

/// `(source, code, identity)`: the key two warnings must share to report
/// the same issue.
type IssueKey = (Option<String>, Option<String>, WarningIdentity);

/// Maps each coded issue to the position of its first warning.
///
/// A cache over [`ComposeReport::warnings`], which is public and also grows
/// through direct `push`/`extend`. Entries past `covered` are indexed on the
/// next lookup, a shrunken vector or a position that no longer holds its
/// issue triggers a rebuild, and report equality ignores the index. An
/// element replaced in place outside `add_warning` is not seen until one of
/// those rebuilds.
#[derive(Debug, Clone, Default)]
struct WarningIndex {
    first: HashMap<IssueKey, usize>,
    covered: usize,
}

impl PartialEq for WarningIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl WarningIndex {
    /// Whether `warnings` already reports `key`; if not, records it at the
    /// position the caller is about to push to.
    fn admit(&mut self, warnings: &[ComposeWarning], key: IssueKey) -> bool {
        if self.covered > warnings.len() {
            self.rebuild(warnings);
        }
        self.index_tail(warnings);
        note_identity_work();
        if let Some(&position) = self.first.get(&key) {
            if warnings.get(position).is_some_and(|warning| warning.has_issue_key(&key)) {
                return false;
            }
            self.rebuild(warnings);
            note_identity_work();
            if self.first.contains_key(&key) {
                return false;
            }
        }
        self.first.insert(key, warnings.len());
        self.covered = warnings.len() + 1;
        true
    }

    fn rebuild(&mut self, warnings: &[ComposeWarning]) {
        self.first.clear();
        self.covered = 0;
        self.index_tail(warnings);
    }

    fn index_tail(&mut self, warnings: &[ComposeWarning]) {
        for (position, warning) in warnings.iter().enumerate().skip(self.covered) {
            if let Some(key) = warning.issue_key() {
                note_identity_work();
                self.first.entry(key).or_insert(position);
            }
        }
        self.covered = warnings.len();
    }
}

#[cfg(test)]
thread_local! {
    /// Identity probes (hash lookups, inserts, and verifications) made on
    /// this thread; the complexity regressions read it.
    static IDENTITY_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[inline]
fn note_identity_work() {
    #[cfg(test)]
    IDENTITY_WORK.with(|work| work.set(work.get() + 1));
}

/// A read of a root that nothing known when it was evaluated defined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownRootCandidate {
    pub(crate) root: String,
    pub(crate) stage: &'static str,
    pub(crate) locus: CandidateLocus,
    pub(crate) event: crate::user_events::catalog::EventAttachment,
}

/// Where an undeclared-property candidate was read, as precisely as the reading
/// surface can prove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CandidateLocus {
    /// A one-based line of the document file.
    Line(usize),
    /// A one-based line of the body the recording stage parsed. The stage
    /// converts it with `unknown_identifiers::directive_locus` before it
    /// rewrites that body; reconciliation treats a leftover as `Document`.
    BodyLine(usize),
    /// A top-level frontmatter key's value.
    FrontmatterKey(String),
    /// Somewhere in the document; no authored line is provable.
    Document,
}

/// Maps a byte range in composed output to its originating source file.
///
/// Populated by `BlockTransclusion` when file content replaces a
/// `::file` directive. Byte positions refer to the final composed content.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceRange {
    /// Start byte offset in the composed output (inclusive).
    pub byte_start: usize,
    /// End byte offset in the composed output (exclusive).
    pub byte_end: usize,
    /// The source file whose content occupies this range.
    pub source_file: PathBuf,
    /// The starting line number in the source file (1-based).
    pub source_start_line: usize,
}

impl ComposeReport {
    /// Creates a new empty report.
    pub fn new() -> Self {
        Self::default()
    }

    /// The source of each value in the composed frontmatter that the document
    /// did not write: how it ranked, who supplied it, and the context its
    /// file references resolve in, by path. A value with no entry at or above
    /// its path is the document's own. The winner is recorded where it is
    /// chosen, so two sources that supplied equal values stay distinct.
    pub fn value_winners(&self) -> &std::sync::Arc<crate::markdown::compose::ValueSources> {
        &self.value_winners
    }

    /// The top-level keys of the composed document's state a child never
    /// inherits: those its effective schema and Darkmatter's baseline mark
    /// `isolated`. `None` for a report that is not a root document's.
    pub fn isolated_keys(&self) -> Option<&std::sync::Arc<std::collections::BTreeSet<String>>> {
        self.isolated_keys.as_ref()
    }

    pub(crate) fn skip_unread_transclusion(&mut self) {
        self.transclusions_skipped += 1;
        self.transclusions_unread += 1;
    }

    /// Returns true if any changes were made by any stage.
    pub fn has_changes(&self) -> bool {
        self.frontmatter_interpolations_applied > 0
            || self.frontmatter_shell_expansions_applied > 0
            || self.replacements_applied > 0
            || self.interpolations_applied > 0
            || self.toc_links_generated > 0
            || self.shell_expansions_applied > 0
            || self.shell_blocks_applied > 0
            || self.link_resolves_applied > 0
            || self.link_normalizations_applied > 0
            || self.cleanup_changed
            || self.page_blocks_rendered > 0
            || self.transclusions_applied > 0
            || self
                .normalization_report
                .as_ref()
                .is_some_and(|r| r.has_changes())
    }

    /// Returns a summary of changes made.
    pub fn summary(&self) -> String {
        if !self.has_changes() {
            return "No changes made".to_string();
        }

        let mut parts = Vec::new();

        if self.frontmatter_interpolations_applied > 0 {
            parts.push(format!(
                "{} frontmatter interpolation(s)",
                self.frontmatter_interpolations_applied
            ));
        }

        if self.frontmatter_shell_expansions_applied > 0 {
            parts.push(format!(
                "{} frontmatter shell expansion(s)",
                self.frontmatter_shell_expansions_applied
            ));
        }

        if self.replacements_applied > 0 {
            parts.push(format!("{} replacement(s)", self.replacements_applied));
        }

        if self.interpolations_applied > 0 {
            parts.push(format!("{} interpolation(s)", self.interpolations_applied));
        }

        if self.toc_links_generated > 0 {
            parts.push(format!("{} toc-link(s)", self.toc_links_generated));
        }

        if self.shell_expansions_applied > 0 {
            parts.push(format!(
                "{} shell expansion(s)",
                self.shell_expansions_applied
            ));
        }

        if self.shell_blocks_applied > 0 {
            parts.push(format!("{} shell block(s)", self.shell_blocks_applied));
        }

        if self.shell_approvals_used > 0 {
            parts.push(format!("{} shell approval(s)", self.shell_approvals_used));
        }

        if self.link_resolves_applied > 0 {
            parts.push(format!("{} link resolve(s)", self.link_resolves_applied));
        }

        if self.link_normalizations_applied > 0 {
            parts.push(format!(
                "{} link normalization(s)",
                self.link_normalizations_applied
            ));
        }

        if self.cleanup_changed {
            parts.push("cleanup applied".to_string());
        }

        if self.page_blocks_rendered > 0 {
            parts.push(format!(
                "{} page block(s) rendered",
                self.page_blocks_rendered
            ));
        }

        if self.page_blocks_skipped > 0 {
            parts.push(format!(
                "{} page block(s) skipped",
                self.page_blocks_skipped
            ));
        }

        if self.transclusions_applied > 0 {
            parts.push(format!("{} transclusion(s)", self.transclusions_applied));
        }

        if self.transclusions_skipped > 0 {
            parts.push(format!(
                "{} transclusion(s) skipped",
                self.transclusions_skipped
            ));
        }

        if let Some(ref norm) = self.normalization_report
            && norm.has_changes()
        {
            parts.push(format!("normalization: {}", norm.summary()));
        }

        if let Some(ref stats) = self.cache_stats
            && stats.has_activity()
        {
            parts.push(format!(
                "cache: {} hit(s), {} miss(es)",
                stats.hits, stats.misses
            ));
        }

        if let Some(ref rf_stats) = self.remote_fetch_stats
            && (rf_stats.fetched > 0 || rf_stats.cache_hits > 0 || rf_stats.not_modified > 0)
        {
            parts.push(format!(
                "remote: {} fetched, {} cached, {} revalidated ({} not-modified, {} stale), \
                 {} denied, {} failed",
                rf_stats.fetched,
                rf_stats.cache_hits,
                rf_stats.revalidations,
                rf_stats.not_modified,
                rf_stats.stale_served,
                rf_stats.policy_denials,
                rf_stats.failures
            ));
        }

        parts.join(", ")
    }

    /// Adds a warning to the report, unless it reports an issue this report
    /// already carries.
    ///
    /// Two warnings report the same issue when both declare a
    /// [`WarningIdentity`] and their `(source, code, subject)` keys match; the
    /// first one added is kept, so its location is the one displayed. Warnings
    /// without an identity are always added.
    pub fn add_warning(&mut self, mut warning: ComposeWarning) {
        warning.attribute_to(self.document.as_deref());
        if let Some(key) = warning.issue_key()
            && !self.warning_index.admit(&self.warnings, key)
        {
            return;
        }
        self.warnings.push(warning);
    }

    /// Adds `warning`, which reports the always-false condition at `condition`
    /// of this document, unless this report already reported that condition.
    pub(crate) fn add_constant_false_condition(&mut self, condition: std::ops::Range<usize>, warning: ComposeWarning) {
        if self.constant_false_conditions.0.insert(condition) {
            self.add_warning(warning);
        }
    }

    /// Gives each `condition/always-false` warning a delivery of its own, as
    /// a fresh observation of the same authored condition: a cached child
    /// report replayed for another inclusion reports its conditions again.
    pub(crate) fn reissue_constant_false_conditions(&mut self) {
        let code = crate::user_events::Classification::Condition(crate::user_events::classification::Condition::AlwaysFalse);
        for warning in &mut self.warnings {
            let classified = warning.event.pending_facts().map(|facts| &facts.classification)
                .or_else(|| warning.event.occurrence().map(|occurrence| &occurrence.facts().classification));
            if classified == Some(&code) {
                warning.event = warning.event.replayed();
            }
        }
    }

    /// [`Self::add_warning`] for each warning, in order.
    pub(crate) fn add_warnings(&mut self, warnings: impl IntoIterator<Item = ComposeWarning>) {
        for warning in warnings {
            self.add_warning(warning);
        }
    }

    /// Adds the skipped-trigger warnings (`dm.schema.invalid_trigger`) in
    /// `warnings` whose trigger this report does not already carry, in order;
    /// any other warning is ignored.
    pub(crate) fn add_trigger_warnings(&mut self, warnings: impl IntoIterator<Item = ComposeWarning>) {
        for warning in warnings {
            let Some(trigger) = warning.invalid_trigger_source() else {
                continue;
            };
            if !self.warnings.iter().any(|kept| kept.invalid_trigger_source().as_ref() == Some(&trigger)) {
                self.add_warning(warning);
            }
        }
    }

    /// Adds a schema advisory unless this report already carries the same
    /// semantic code and referenced path.
    pub(crate) fn add_schema_advisory(
        &mut self,
        advisory: &SchemaAdvisory,
        consumer: impl Into<PathBuf>,
    ) {
        self.add_warning(ComposeWarning::from_schema_advisory(advisory, consumer));
    }

    /// Attributes every document-scoped warning identity that does not yet
    /// name a document to `document`, then drops warnings that the
    /// attribution made duplicates.
    ///
    /// Each document's pipeline calls this before its report is merged into a
    /// parent, so a child's issues stay distinct from the parent's and from a
    /// sibling's, while repeats inside one document collapse.
    pub(crate) fn attribute_to_document(&mut self, document: &std::path::Path) {
        let mut attributed = Vec::with_capacity(self.warnings.len());
        for mut warning in std::mem::take(&mut self.warnings) {
            if let Some(identity) = warning.identity.as_mut() {
                identity.subject.attribute_to(document);
            }
            attributed.push(warning);
        }
        self.add_warnings(attributed);
    }

    /// Reports the call advisories held for the guarded target whose token
    /// starts at `authored` in the authored body (see
    /// [`Self::held_advisories`]), the first time it is reached: a target a
    /// collection repeats warns once per authored site, as the passive check
    /// reports any other call.
    pub(crate) fn deliver_held_advisories(&mut self, authored: usize) {
        let held = self.held_advisories.take(authored);
        self.add_warnings(held);
    }

    /// Merges another report into this one.
    pub fn merge(&mut self, mut other: ComposeReport) {
        self.frontmatter_interpolations_applied += other.frontmatter_interpolations_applied;
        self.frontmatter_shell_expansions_applied += other.frontmatter_shell_expansions_applied;
        self.replacements_applied += other.replacements_applied;
        self.interpolations_applied += other.interpolations_applied;
        self.toc_links_generated += other.toc_links_generated;
        self.shell_expansions_applied += other.shell_expansions_applied;
        self.shell_blocks_applied += other.shell_blocks_applied;
        self.shell_approvals_used += other.shell_approvals_used;
        self.link_resolves_applied += other.link_resolves_applied;
        self.link_normalizations_applied += other.link_normalizations_applied;
        self.cleanup_changed |= other.cleanup_changed;
        self.page_blocks_rendered += other.page_blocks_rendered;
        self.page_blocks_skipped += other.page_blocks_skipped;
        self.transclusions_applied += other.transclusions_applied;
        self.transclusions_skipped += other.transclusions_skipped;
        self.transclusions_unread += other.transclusions_unread;
        self.max_transclusion_depth = self
            .max_transclusion_depth
            .max(other.max_transclusion_depth);

        if self.normalization_report.is_none() {
            self.normalization_report = other.normalization_report.take();
        }

        self.add_warnings(other.warnings.drain(..));

        // Merge cache stats
        match (&mut self.cache_stats, other.cache_stats) {
            (Some(self_stats), Some(ref other_stats)) => self_stats.merge(other_stats),
            (None, Some(other_stats)) => self.cache_stats = Some(other_stats),
            _ => {}
        }

        // Merge perf reports
        match (&mut self.perf, other.perf) {
            (Some(self_perf), Some(ref other_perf)) => self_perf.merge(other_perf),
            (None, Some(other_perf)) => self.perf = Some(other_perf),
            _ => {}
        }

        merge_read_sets(&mut self.read_set, other.read_set);

        // Deferred keys accumulate across recursive child pipelines.
        self.deferred_frontmatter_keys
            .extend(other.deferred_frontmatter_keys);
        for candidate in other.unknown_root_candidates.take() {
            self.unknown_root_candidates.push_first(candidate);
        }
    }

    /// Records the undeclared-property `roots` one stage read, each at `locus(root)`.
    ///
    /// Only a root's first read is kept (and located): the document warns
    /// once per root, at its first authored location.
    pub(crate) fn add_unknown_root_candidates(
        &mut self,
        stage: &'static str,
        roots: Vec<crate::markdown::compose::expression::absence::MissingRoot>,
        locus: impl Fn(&crate::markdown::compose::expression::absence::MissingRoot) -> CandidateLocus,
    ) {
        for root in roots {
            if self.unknown_root_candidates.contains(&root.root) {
                continue;
            }
            let locus = locus(&root);
            self.unknown_root_candidates.push_first(UnknownRootCandidate {
                event: Default::default(),
                root: root.root,
                stage,
                locus,
            });
        }
    }
}

/// A warning generated during compose processing.
///
/// Warnings indicate non-fatal issues that did not prevent the
/// transform from completing. A failing expression in a full document is
/// never one: it fails composition whatever `fail_fast` says. The expression
/// failure codes are emitted only by best-effort callers (a lenient subtree,
/// preflight discovery).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeWarning {
    /// The stage that generated this warning.
    pub stage: String,

    /// Human-readable description of the issue.
    pub message: String,

    /// Line number where the issue occurred (1-indexed), if applicable. Most
    /// producers count it in the current body, so it is for a terminal row;
    /// [`Self::location`] is what a diagnostic may publish.
    pub line_number: Option<usize>,

    /// Stable producer identity when the warning originates from a typed
    /// diagnostic source.
    pub source: Option<String>,

    /// Stable machine-readable code when available.
    pub code: Option<String>,

    /// Referenced file associated with the warning, when applicable.
    pub path: Option<PathBuf>,

    /// Root document that consumed the advisory.
    pub consumer: Option<PathBuf>,

    /// The failure class, when the warning reports a file reference that
    /// failed and was tolerated (a transclusion replaced by a notice).
    pub resolution_failure: Option<biscuit_file::ResolutionFailure>,

    pub(crate) recovered_inclusion: Option<Box<RecoveredInclusion>>,

    /// The diagnostic of the failure this warning reports as tolerated, at
    /// its error grade: the record its remedy, notes, and reference evidence
    /// are read from. Set only by [`Self::from_failure`], so a tolerated
    /// failure's warning is never published without its fix.
    pub(crate) failure: Option<Box<ToleratedFailure>>,

    /// Which issue this warning reports, when its family declares one.
    /// Set only by a family's constructor; see [`WarningIdentity`].
    pub(crate) identity: Option<WarningIdentity>,

    /// The shared diagnostic of a warning backed by a finding.
    pub diagnostic: Option<Box<crate::markdown::compose::expression::Diagnostic>>,

    /// Shared classified observation; never changes warning equality or identity.
    pub event: crate::user_events::catalog::EventAttachment,

    /// The producer reports a notice without raising a user event.
    pub(crate) routine: bool,

    /// The finding owns human presentation. Producers with an existing
    /// terminal message can attach a diagnostic for data output alone.
    pub(crate) use_finding_presentation: bool,

    /// The file the warning is about: the document that reported it unless
    /// the producer named another. A child's warning keeps its child through
    /// a merge into the parent.
    pub(crate) document: Option<PathBuf>,

    /// The warning's proven authored position in [`Self::document`].
    pub(crate) location: Option<WarningLocation>,

    /// What only a terminal shows of the warning's record: the authored
    /// line at [`Self::location`], when its producer held that text. Not
    /// part of the warning's equality.
    pub(crate) display: crate::markdown::compose::expression::DiagnosticDisplay,
}

/// A failure composition tolerated, as its [`ComposeWarning`] keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToleratedFailure {
    /// The failure's own record, at error severity.
    pub(crate) record: crate::markdown::compose::expression::Diagnostic,
    /// The failure's remedy, which tells a record that lost its fix from a
    /// failure that has none.
    pub(crate) remedy: crate::markdown::errors::Remedy,
}

/// An inclusion removed by composition. Only a resolved no-match can repeat
/// the reference check, and an unknown enclosing site prevents a match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecoveredInclusion {
    pub(crate) missing_reference: Option<String>,
    /// The enclosing inclusions, innermost first; `None` when one of them
    /// could not be placed.
    pub(crate) enclosing: Option<Vec<crate::markdown::reference::ReferenceTrailStep>>,
    /// The section key of a `prologue:`/`epilogue:` inclusion: its slot when
    /// no authored position places it.
    pub(crate) section: Option<crate::findings::SectionKey>,
    /// The document and key of a supplied section value: its slot wherever
    /// the warning shows it, which may be the supplier's own file.
    pub(crate) supplied_slot: Option<(PathBuf, crate::findings::SectionKey)>,
}

/// Where a warning sits in its document as written. Never a current-body
/// coordinate: a stage may have moved those.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WarningLocation {
    pub(crate) line: usize,
    pub(crate) column: Option<usize>,
    pub(crate) span: Option<std::ops::Range<usize>>,
}

/// A failed composition with the warnings it had reported before the
/// failure ([`Markdown::compose_with_warnings`](crate::markdown::Markdown::compose_with_warnings)).
#[derive(Debug)]
pub struct ComposeFailure {
    pub error: crate::markdown::types::MarkdownError,
    pub warnings: Vec<ComposeWarning>,
    /// What the command's expressions had read when it stopped; see
    /// [`ComposeReport::read_set`].
    pub read_set: Vec<String>,
}

/// Unions `other` into the sorted, deduplicated `read_set`.
pub(crate) fn merge_read_sets(read_set: &mut Vec<String>, other: Vec<String>) {
    if other.is_empty() {
        return;
    }
    read_set.extend(other);
    read_set.sort();
    read_set.dedup();
}

/// The issue a coded warning reports, so each issue is reported once.
///
/// A report keys a warning by `(source, code, subject)`. Each coded-warning
/// family chooses its subject in its constructor. The key never includes the
/// message: message is prose, not identity, and keying on it would merge
/// distinct advisories and split reworded ones.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct WarningIdentity {
    pub(crate) subject: WarningSubject,
}

/// What a coded warning is about.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum WarningSubject {
    /// A referenced file. Schema advisories use the referenced schema, which
    /// keeps their key exactly `(source, code, path)`, and so they collapse
    /// across every document that references that schema.
    Path(PathBuf),
    /// An embedded schema-bundle document, which names no host file and so
    /// must never become a path, link, or watch. Invalid embedded triggers
    /// collapse across every document that discovers them.
    Embedded {
        /// The bundle's name.
        bundle: String,
        /// The document's file name inside the bundle.
        name: String,
    },
    /// An unresolved identifier root, once per source document no matter how
    /// many times it is referenced there.
    Root {
        /// Source document; `None` until the document's pipeline attributes it.
        document: Option<PathBuf>,
        /// The normalized root name.
        name: String,
    },
    /// One expression, once per source document no matter how many times it
    /// is reported.
    Expression {
        /// Source document; `None` until the document's pipeline attributes it.
        document: Option<PathBuf>,
        /// Which scanned text `origin` indexes, when a document is scanned
        /// as more than one text (a frontmatter key path); `None` for the body.
        scope: Option<String>,
        origin: ExpressionOrigin,
    },
    /// One near-miss key on one object, once per source document however
    /// many verdicts a composition runs.
    SchemaKey {
        /// Source document; `None` until the document's pipeline attributes it.
        document: Option<PathBuf>,
        /// The owning object's JSON Pointer.
        path: String,
        key: String,
    },
    /// One link's title, once per source document however many times a pass
    /// reaches it (a repeated `::map` copy, a second scan of the same body).
    LinkTitle {
        /// Source document; `None` until the document's pipeline attributes it.
        document: Option<PathBuf>,
        /// Where the link starts in that document's authored text, or the
        /// construct that wrote it.
        start: usize,
    },
}

/// Where an expression was observed in a scanned text.
///
/// Byte offsets into the text as the caller supplied it. Every expression is
/// authored: a scan never reads text an expression produced.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum ExpressionOrigin {
    /// The expression is authored in the scanned text.
    Authored(std::ops::Range<usize>),
}

impl WarningSubject {
    fn attribute_to(&mut self, source_document: &std::path::Path) {
        match self {
            Self::Path(_) | Self::Embedded { .. } => {}
            Self::Root { document, .. }
            | Self::Expression { document, .. }
            | Self::LinkTitle { document, .. }
            | Self::SchemaKey { document, .. } => {
                if document.is_none() {
                    *document = Some(source_document.to_path_buf());
                }
            }
        }
    }
}

impl ComposeWarning {
    /// The same classified record used by machine and lifecycle projections.
    pub fn user_event(&self) -> Option<std::sync::Arc<crate::user_events::UserEvent>> {
        self.event.finished().or_else(|| self.diagnostic.as_deref().and_then(|record| record.user_event()))
    }

    /// Code of the `unknown context variable` warning.
    pub const UNKNOWN_CONTEXT_VARIABLE_CODE: &'static str = "dm.expression.unknown_context_variable";
    /// Code of the undeclared-property advisory, shared with DMLS.
    pub const UNDECLARED_PROPERTY_CODE: &'static str = "dm.expression.undeclared_property";
    /// Producer of the undeclared-property advisory.
    pub const EXPRESSION_SOURCE: &'static str = "darkmatter.expression";
    /// Code of a lenient expression parse failure.
    pub const EXPRESSION_PARSE_FAILURE_CODE: &'static str = "dm.expression.parse_failure";
    /// Code of a lenient expression evaluation failure.
    pub const EXPRESSION_EVALUATION_FAILURE_CODE: &'static str =
        "dm.expression.evaluation_failure";
    /// Code of the warning for a file symlink a glob reference left out
    /// because its target lies outside the file tree. Shared by
    /// `find_files()` and `::file-links`.
    pub const GLOB_SKIPPED_SYMLINK_CODE: &'static str = "dm.glob.skipped_symlink";

    /// Producer of the link-title warnings.
    pub const LINK_TITLE_SOURCE: &'static str = "darkmatter.link";

    /// Creates a new warning.
    pub fn new(stage: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            stage: stage.into(),
            message: message.into(),
            line_number: None,
            source: None,
            code: None,
            path: None,
            consumer: None,
            resolution_failure: None,
            recovered_inclusion: None,
            failure: None,
            identity: None,
            diagnostic: None,
            use_finding_presentation: false,
            document: None,
            location: None,
            display: Default::default(),
            event: Default::default(),
            routine: false,
        }
    }

    /// Report a routine notice with the ordinary warning envelope.
    pub(crate) fn routine_notice(stage: impl Into<String>, message: impl Into<String>) -> Self {
        Self { routine: true, ..Self::new(stage, message) }
    }

    /// Capture a producer's verdict before the pipeline places the warning.
    pub(crate) fn with_event_facts(
        self,
        classification: crate::user_events::Classification,
        detail: serde_json::Value,
    ) -> Self {
        let facts = crate::user_events::EventFacts::new(
            classification, detail, crate::user_events::EventSeverity::Warn, chrono::Utc::now(),
        ).expect("typed warning detail serializes");
        self.event.defer(facts);
        self
    }

    /// A directive remains valid when it ignores an unrecognized option.
    pub(crate) fn unknown_directive_option(
        stage: &str, directive: &str, option: &str, message: String,
    ) -> Self {
        use crate::user_events::{Classification, classification::Directive};
        let detail = serde_json::json!({"reason": "unknown_option", "directive": directive, "option": option});
        Self::new(stage, message).with_event_facts(Classification::Directive(Directive::InvalidOption), detail)
    }

    /// A warning whose human and data output use the same finding.
    pub fn from_finding(stage: impl Into<String>, diagnostic: crate::findings::Diagnostic) -> Self {
        let mut warning = Self::new(stage, diagnostic.message.clone());
        warning.code = Some(diagnostic.code.clone());
        warning.diagnostic = Some(Box::new(diagnostic));
        warning.use_finding_presentation = true;
        warning
    }

    /// A warning reporting `error`, a failure composition tolerated (an
    /// inclusion it removed, a directive it skipped), under the tolerated
    /// `code` and `message`: the one way to build one. Its diagnostic is the
    /// failure's own record lowered to a warning, so it keeps the failure's
    /// remedy, notes, and reference evidence on every route; its location
    /// and identity are the warning's.
    pub(crate) fn from_failure(
        stage: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
        error: &crate::markdown::MarkdownError,
    ) -> Self {
        let record = crate::markdown::compose::report_diagnostics::error_diagnostics(error).pop();
        let mut warning = Self::new(stage, message);
        warning.code = Some(code.into());
        warning.failure = record.map(|record| Box::new(ToleratedFailure { record, remedy: error.remedy() }));
        warning
    }

    /// This tolerated failure's warning with `hint` as its fix, for a
    /// recovery that makes the failure's own advice inapplicable.
    #[must_use]
    pub(crate) fn with_recovery_hint(mut self, hint: &str) -> Self {
        if let Some(failure) = self.failure.as_deref_mut() {
            failure.record.hint = Some(hint.to_string());
            failure.remedy = crate::markdown::errors::Remedy::fix(hint);
        }
        self
    }

    /// Records, as the `recovery` fact of the tolerated failure's event, the
    /// token for what the run used in place of the failed result.
    pub(crate) fn with_recovery(mut self, recovery: &'static str) -> Self {
        if let Some(failure) = self.failure.as_deref_mut()
            && let Some(occurrence) = failure.record.event.occurrence()
        {
            let fields = serde_json::json!({"recovery": recovery}).as_object().expect("typed recovery fields").clone();
            failure.record.event = occurrence.with_detail_fields(fields).into();
        }
        self
    }

    /// The warning's Prose markup, including its code when requested by a
    /// policy-stop report. Finding locations are relative to `launch_dir`
    /// when available.
    #[must_use]
    pub fn terminal_markup(&self, launch_dir: Option<&Path>, show_code: bool) -> String {
        use biscuit_terminal::components::prose::Prose;
        use std::fmt::Write as _;

        // A tolerated failure is shown as its record, remedy included.
        let projected = self.failure.is_some().then(|| crate::markdown::compose::report_diagnostics::warning_diagnostic(self));
        let finding = self.diagnostic.as_deref().filter(|_| self.use_finding_presentation).or(projected.as_ref());
        let mut markup = finding.map_or_else(
            || self.message.clone(),
            |finding| Prose::escape_text_outside_code_spans(&finding.message),
        );
        if show_code && let Some(code) = &self.code {
            let _ = write!(markup, " <dim>({})</dim>", Prose::escape_text(code));
        }
        if let Some(finding) = finding {
            for detail in crate::findings::finding_details(launch_dir, finding) {
                let _ = write!(markup, "\n{}", Prose::escape_text(&detail));
            }
            if let Some(hint) = &finding.hint {
                let _ = write!(markup, "\n<dim>hint:</dim> {}", Prose::escape_text_outside_code_spans(hint));
            }
        }
        markup
    }

    /// This warning, reporting a tolerated file-reference failure of class
    /// `failure`.
    #[must_use]
    pub fn with_resolution_failure(mut self, failure: Option<biscuit_file::ResolutionFailure>) -> Self {
        self.resolution_failure = failure;
        self
    }

    /// Projects a typed schema advisory into the compose warning model.
    pub(crate) fn from_schema_advisory(
        advisory: &SchemaAdvisory,
        consumer: impl Into<PathBuf>,
    ) -> Self {
        let path = biscuit_file::canonicalize_simplified(advisory.path())
            .unwrap_or_else(|_| advisory.path().to_path_buf());
        Self {
            source: Some(advisory.source().to_string()),
            code: Some(advisory.code().to_string()),
            identity: Some(WarningIdentity {
                subject: WarningSubject::Path(path.clone()),
            }),
            document: Some(path.clone()),
            path: Some(path),
            consumer: Some(consumer.into()),
            ..Self::new("schema_validation", advisory.message())
        }
    }

    /// Projects a schema trigger discovery skipped into the compose warning
    /// model: a coded schema warning about the trigger, never about the
    /// document `consumer` that discovered it.
    ///
    /// A disk trigger's identity and `path` are its normalized path; an
    /// embedded trigger has no `path`. Either way the warning collapses
    /// across every document and pass that discovers the same trigger. The
    /// shared record names the trigger file, at the finding's
    /// [`position`](simplified_schema::triggers::InvalidTriggerFinding::position)
    /// when it has one; an embedded trigger names no file and is source-free.
    pub(crate) fn from_invalid_trigger(
        finding: &simplified_schema::triggers::InvalidTriggerFinding,
        consumer: impl Into<PathBuf>,
    ) -> Self {
        use simplified_schema::triggers::TriggerSource;
        let (path, subject) = match finding.identity() {
            TriggerSource::File(path) => (Some(path.clone()), WarningSubject::Path(path.clone())),
            TriggerSource::Embedded { bundle, name } => (
                None,
                WarningSubject::Embedded {
                    bundle: bundle.clone(),
                    name: name.clone(),
                },
            ),
        };
        let message = finding.message();
        // The record's source is the trigger file at the finding's position.
        // `line_number` stays `None`: it counts lines of the consuming
        // document, which the trigger's line does not.
        let mut diagnostic = crate::markdown::compose::expression::Diagnostic {
            code: finding.code().to_string(),
            severity: crate::markdown::compose::expression::Severity::Warning,
            message: message.clone(),
            source: path.as_ref().map(|file| {
                use crate::markdown::compose::expression::DiagnosticSource;
                match finding.position() {
                    Some((line, column)) => DiagnosticSource::at(Some(file.clone()), line, column),
                    None => DiagnosticSource::file_only(Some(file.clone())),
                }
            }),
            expected_type: None,
            actual_type: None,
            span: None,
            reference_details: None,
            data_location: None,
            grants_needed: None,
            contract_violation: None,
            detail: None,
            schema_default: None,
            related: Vec::new(),
            hint: None,
            notes: Vec::new(),
            trail: crate::findings::Trail::default(),
            identity: Default::default(),
            display: Default::default(),
            event: Default::default(),
        };
        crate::user_events::document_schema::trigger_finding(&mut diagnostic, finding, true);
        let event = diagnostic.event.clone();
        Self {
            source: Some(finding.source_family().to_string()),
            code: Some(finding.code().to_string()),
            identity: Some(WarningIdentity { subject }),
            path,
            consumer: Some(consumer.into()),
            diagnostic: Some(Box::new(diagnostic)),
            event,
            ..Self::new("schema_validation", message)
        }
    }

    /// A link whose title raised `notice`, at `location` when its document has
    /// authored positions. `start` is the link's identity (see
    /// [`WarningSubject::LinkTitle`]). `link` is the link as a code span for
    /// the compatibility message; the event names only its `destination`.
    pub(crate) fn from_link_title(
        notice: &renderable::output::link_metadata::LinkTitleNotice,
        link: &str,
        destination: &str,
        start: usize,
        location: Option<(PathBuf, crate::markdown::reference::types::AuthoredReferenceLocation)>,
    ) -> Self {
        use renderable::output::link_metadata::LinkTitleNotice;
        let message = match notice {
            LinkTitleNotice::Malformed { reason, .. } => {
                format!("the link {link} has a malformed structured title, read as plain text: {reason}")
            }
            LinkTitleNotice::Legacy => format!(
                "the link {link} has a legacy `key=value` title, read as plain text with no attributes applied; run `md clean` to migrate it to JSON5"
            ),
        };
        let (path, line_number, source, span, excerpt) = match location {
            Some((file, location)) => (
                Some(file.clone()),
                Some(location.line),
                Some(crate::markdown::compose::expression::DiagnosticSource {
                    file: Some(file.clone()),
                    line: Some(location.line),
                    column: Some(location.column),
                    section: None,
                    inserted: location.inserted,
                }),
                Some(location.span.clone()),
                location.excerpt(Some(file)),
            ),
            None => (None, None, None, None, None),
        };
        let diagnostic = crate::markdown::compose::expression::Diagnostic {
            code: crate::markdown::compose::policy::link_title_code(notice).to_string(),
            severity: crate::markdown::compose::expression::Severity::Warning,
            message: message.clone(),
            source,
            expected_type: None,
            actual_type: None,
            span,
            reference_details: None,
            data_location: None,
            grants_needed: None,
            contract_violation: None,
            detail: None,
            schema_default: None,
            related: Vec::new(),
            hint: None,
            notes: Vec::new(),
            trail: crate::findings::Trail::default(),
            identity: Default::default(),
            display: Default::default(),
            event: Default::default(),
        }
        .with_excerpt(excerpt);
        use crate::user_events::{Classification, classification::Link};
        let (classification, detail) = match notice {
            LinkTitleNotice::Malformed { ignored, .. } if ignored.is_empty() => {
                (Classification::Link(Link::Malformed), serde_json::json!({"reason": "malformed_title", "reference": destination}))
            }
            LinkTitleNotice::Malformed { ignored, .. } => (Classification::Link(Link::Malformed),
                serde_json::json!({"reason": "malformed_title", "reference": destination, "ignored": ignored})),
            LinkTitleNotice::Legacy => (Classification::Link(Link::Deprecated), serde_json::json!({"reason": "legacy_title", "reference": destination})),
        };
        Self {
            line_number,
            source: Some(Self::LINK_TITLE_SOURCE.to_string()),
            path,
            identity: Some(WarningIdentity { subject: WarningSubject::LinkTitle { document: None, start } }),
            ..Self::from_finding("link_titles", diagnostic)
        }
        .with_event_facts(classification, detail)
    }

    /// The trigger a [`Self::from_invalid_trigger`] warning reports: the
    /// finding's [`identity`](simplified_schema::triggers::InvalidTriggerFinding::identity),
    /// so a host that also reads discovery findings directly can recognize
    /// the same trigger. `None` for every other warning.
    #[must_use]
    pub fn invalid_trigger_source(&self) -> Option<simplified_schema::triggers::TriggerSource> {
        use simplified_schema::triggers::TriggerSource;
        if self.code.as_deref() != Some(crate::markdown::schemas::SCHEMA_INVALID_TRIGGER_CODE) {
            return None;
        }
        match &self.identity.as_ref()?.subject {
            WarningSubject::Path(path) => Some(TriggerSource::File(path.clone())),
            WarningSubject::Embedded { bundle, name } => Some(TriggerSource::Embedded {
                bundle: bundle.clone(),
                name: name.clone(),
            }),
            WarningSubject::Root { .. }
            | WarningSubject::Expression { .. }
            | WarningSubject::LinkTitle { .. }
            | WarningSubject::SchemaKey { .. } => None,
        }
    }

    /// An `unknown context variable` warning for the `ctx.*` group `name`.
    ///
    /// One per source document per group: `ctx.toady` and `ctx.toady.x`
    /// referenced anywhere in one document are one issue.
    pub(crate) fn unknown_context_variable(
        stage: impl Into<String>,
        message: impl Into<String>,
        name: &str,
    ) -> Self {
        Self {
            code: Some(Self::UNKNOWN_CONTEXT_VARIABLE_CODE.to_string()),
            identity: Some(WarningIdentity {
                subject: WarningSubject::Root {
                    document: None,
                    name: format!("ctx.{name}"),
                },
            }),
            ..Self::new(stage, message)
        }
    }

    /// An undeclared-property advisory for the root `name`, read in
    /// `document` (at `line` when provable). One per source document per root:
    /// every read of `name` there is one issue.
    pub(crate) fn undeclared_property(
        stage: impl Into<String>,
        message: impl Into<String>,
        name: &str,
        document: Option<PathBuf>,
        line: Option<usize>,
    ) -> Self {
        Self {
            source: Some(Self::EXPRESSION_SOURCE.to_string()),
            code: Some(Self::UNDECLARED_PROPERTY_CODE.to_string()),
            identity: Some(WarningIdentity {
                subject: WarningSubject::Root {
                    document: None,
                    name: name.to_string(),
                },
            }),
            location: line.map(|line| WarningLocation { line, column: None, span: None }),
            document: document.clone(),
            path: document,
            line_number: line,
            ..Self::new(stage, message)
        }
    }

    /// This warning showing `excerpt`, the authored line at its location.
    #[must_use]
    pub(crate) fn with_excerpt(mut self, excerpt: Option<crate::markdown::compose::expression::DiagnosticExcerpt>) -> Self {
        self.display.excerpt = excerpt;
        self
    }

    /// Near-miss key advice ([`simplified_schema::ValidationProblemCode::NearMissKey`])
    /// on `document`'s frontmatter: a warning that never fails the verdict,
    /// with the same record DMLS reports. `located_in` is the loaded text
    /// that `problem`'s position counts, which its authored key is captured
    /// from.
    pub(crate) fn schema_key_advice(
        problem: &simplified_schema::ValidationProblem,
        document: &std::path::Path,
        located_in: Option<&std::sync::Arc<str>>,
    ) -> Self {
        let diagnostic =
            crate::markdown::compose::report_diagnostics::key_advice_diagnostic(problem, document, located_in);
        let message = match &problem.hint {
            Some(hint) => format!("{}; {hint}", problem.message),
            None => problem.message.clone(),
        };
        let location = problem.line.map(|line| WarningLocation {
            line: line as usize,
            column: problem.column.map(|column| column as usize),
            span: None,
        });
        Self {
            source: Some("darkmatter.schema".to_string()),
            identity: Some(WarningIdentity {
                subject: WarningSubject::SchemaKey {
                    document: None,
                    path: problem.path.clone(),
                    key: problem.offending_property.clone().unwrap_or_default(),
                },
            }),
            line_number: location.as_ref().map(|location| location.line),
            location,
            document: diagnostic.source.as_ref().and_then(|source| source.file.clone()),
            path: diagnostic.source.as_ref().and_then(|source| source.file.clone()),
            message,
            ..Self::from_finding("schema_validation", diagnostic)
        }
    }

    /// A lenient expression parse or evaluation failure at `origin` in the
    /// scanned text.
    pub(crate) fn expression_failure(
        stage: impl Into<String>,
        message: impl Into<String>,
        code: &'static str,
        origin: ExpressionOrigin,
    ) -> Self {
        Self {
            code: Some(code.to_string()),
            identity: Some(WarningIdentity {
                subject: WarningSubject::Expression {
                    document: None,
                    scope: None,
                    origin,
                },
            }),
            ..Self::new(stage, message)
        }
    }

    /// A file symlink a glob reference matched but left out, because its
    /// target lies outside the file tree. One per link: the same link reached
    /// by two globs, or by one glob evaluated twice, is one issue.
    pub(crate) fn skipped_symlink(stage: impl Into<String>, entry: &biscuit_file::SkippedEntry) -> Self {
        let link = biscuit_file::to_forward_slash_string(&entry.link);
        let target = biscuit_file::to_forward_slash_string(&entry.target);
        Self {
            code: Some(Self::GLOB_SKIPPED_SYMLINK_CODE.to_string()),
            identity: Some(WarningIdentity {
                subject: WarningSubject::Path(entry.link.clone()),
            }),
            path: Some(entry.link.clone()),
            ..Self::routine_notice(
                stage,
                format!("skipped `{link}`: it links to `{target}`, which is outside the file tree"),
            )
        }
    }

    /// Names the scanned text an expression-failure identity indexes, when
    /// one document is scanned as several texts. Other families are unchanged.
    #[must_use]
    pub(crate) fn in_scope(mut self, scope: &str) -> Self {
        if let Some(WarningIdentity {
            subject: WarningSubject::Expression { scope: slot, .. },
        }) = self.identity.as_mut()
            && slot.is_none()
        {
            *slot = Some(scope.to_string());
        }
        self
    }

    /// Adds a line number to this warning.
    #[must_use]
    pub fn at_line(mut self, line: usize) -> Self {
        self.line_number = Some(line);
        self
    }

    /// This warning, proven to sit at `span` of the loaded `document`. A
    /// span that retained its loaded text supplies the warning's authored
    /// line once the document is named.
    #[must_use]
    pub(crate) fn at_authored(mut self, document: Option<PathBuf>, span: &crate::markdown::types::AuthoredSpan) -> Self {
        self.document = document.or(self.document);
        self.location = Some(WarningLocation { line: span.line(), column: Some(span.column()), span: Some(span.range()) });
        if let Some(excerpt) = self.document.clone().and_then(|document| span.excerpt(Some(document))) {
            self.display.excerpt = Some(excerpt);
        }
        self
    }

    /// The file the warning is about: the document that reported it, unless
    /// the producer named another; `None` before a report attributes it.
    pub fn document(&self) -> Option<&std::path::Path> {
        self.document.as_deref()
    }

    /// The target of a tolerated inclusion whose file did not resolve.
    pub fn recovered_reference(&self) -> Option<&str> {
        self.recovered_inclusion.as_ref()?.missing_reference.as_deref()
    }

    /// Whether the warning reports an inclusion composition could recover.
    pub fn is_recovered_inclusion(&self) -> bool {
        self.recovered_inclusion.is_some()
    }

    /// Names `document` as this warning's file unless it already names one.
    pub(crate) fn attribute_to(&mut self, document: Option<&std::path::Path>) {
        if self.document.is_none() {
            self.document = document.map(std::path::Path::to_path_buf);
        }
    }

    /// The `(source, code, subject)` key, for a warning whose family
    /// declares an identity.
    fn issue_key(&self) -> Option<IssueKey> {
        let identity = self.identity.clone()?;
        Some((self.source.clone(), self.code.clone(), identity))
    }

    fn has_issue_key(&self, (source, code, identity): &IssueKey) -> bool {
        self.identity.as_ref() == Some(identity) && &self.source == source && &self.code == code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_warning(name: &str, message: &str) -> ComposeWarning {
        ComposeWarning::unknown_context_variable("interpolation", message, name)
    }

    fn authored_failure(span: std::ops::Range<usize>, message: &str) -> ComposeWarning {
        ComposeWarning::expression_failure(
            "interpolation",
            message,
            ComposeWarning::EXPRESSION_PARSE_FAILURE_CODE,
            ExpressionOrigin::Authored(span),
        )
    }

    fn identity_work() -> usize {
        IDENTITY_WORK.with(std::cell::Cell::get)
    }

    fn missing(root: &str) -> crate::markdown::compose::expression::absence::MissingRoot {
        crate::markdown::compose::expression::absence::MissingRoot {
            root: root.to_string(),
            span: None,
        }
    }

    fn report_of(document: &str, warnings: Vec<ComposeWarning>) -> ComposeReport {
        let mut report = ComposeReport::new();
        report.add_warnings(warnings);
        report.attribute_to_document(std::path::Path::new(document));
        report
    }

    #[test]
    fn the_add_path_keeps_the_first_of_two_same_issue_warnings() {
        let mut report = ComposeReport::new();
        report.add_warning(root_warning("toady", "first").at_line(3));
        report.add_warning(root_warning("toady", "reworded").at_line(9));

        assert_eq!(report.warnings.len(), 1);
        assert_eq!(report.warnings[0].message, "first");
        assert_eq!(report.warnings[0].line_number, Some(3));
    }

    /// Message is prose, not identity: identical prose for two different
    /// issues stays two warnings.
    #[test]
    fn identical_messages_with_different_identities_stay_distinct() {
        let mut report = ComposeReport::new();
        report.add_warning(root_warning("toady", "same prose"));
        report.add_warning(root_warning("fooo", "same prose"));
        report.add_warning(authored_failure(0..5, "same prose"));
        report.add_warning(authored_failure(6..11, "same prose"));

        assert_eq!(report.warnings.len(), 4, "{:?}", report.warnings);
    }

    #[test]
    fn warnings_without_an_identity_are_never_collapsed() {
        let mut report = ComposeReport::new();
        report.add_warning(ComposeWarning::new("interpolation", "plain"));
        report.add_warning(ComposeWarning::new("interpolation", "plain"));

        assert_eq!(report.warnings.len(), 2);
    }

    #[test]
    fn merge_collapses_one_documents_repeats_but_not_two_documents_issues() {
        let mut root = report_of("root.md", vec![root_warning("toady", "root")]);
        let first_child = report_of("a.md", vec![root_warning("toady", "a")]);
        let first_child_again = report_of("a.md", vec![root_warning("toady", "a again")]);
        let second_child = report_of("b.md", vec![root_warning("toady", "b")]);

        root.merge(first_child);
        root.merge(first_child_again);
        root.merge(second_child);

        let messages: Vec<&str> = root.warnings.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(messages, ["root", "a", "b"]);
    }

    /// Attribution never overwrites a child's document, and repeats that only
    /// become identical once attributed are collapsed then.
    #[test]
    fn attribution_keeps_child_documents_and_collapses_newly_equal_repeats() {
        let child = report_of("child.md", vec![root_warning("toady", "child")]);
        let mut parent = ComposeReport::new();
        parent.add_warning(root_warning("toady", "parent"));
        parent.merge(child);
        parent.warnings.push(root_warning("toady", "parent repeat"));

        parent.attribute_to_document(std::path::Path::new("parent.md"));

        let messages: Vec<&str> = parent.warnings.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(messages, ["parent", "child"]);
    }

    /// A frontmatter document is scanned once per value, so the same offsets
    /// in two values are two expressions.
    #[test]
    fn expression_failures_in_different_scopes_do_not_alias() {
        let mut report = ComposeReport::new();
        report.add_warning(authored_failure(4..10, "a").in_scope("title"));
        report.add_warning(authored_failure(4..10, "b").in_scope("summary"));
        report.add_warning(authored_failure(4..10, "c").in_scope("title"));

        let messages: Vec<&str> = report.warnings.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(messages, ["a", "b"]);
    }

    /// `in_scope` only scopes expression failures; a root warning's identity
    /// is per document, never per scanned text.
    #[test]
    fn scoping_leaves_root_identities_per_document() {
        let mut report = ComposeReport::new();
        report.add_warning(root_warning("toady", "title").in_scope("title"));
        report.add_warning(root_warning("toady", "body"));

        assert_eq!(report.warnings.len(), 1);
    }

    /// The schema-advisory family's key is exactly `(source, code, path)`: the
    /// consumer and message are not part of it.
    #[test]
    fn schema_advisory_identity_is_source_code_and_path() {
        let advisory = |consumer: &str, message: &str| ComposeWarning {
            source: Some(SchemaAdvisory::SOURCE.to_string()),
            code: Some("dm.schema.missing_simplified_envelope".to_string()),
            path: Some(PathBuf::from("schema.yaml")),
            consumer: Some(PathBuf::from(consumer)),
            identity: Some(WarningIdentity {
                subject: WarningSubject::Path(PathBuf::from("schema.yaml")),
            }),
            ..ComposeWarning::new("schema_validation", message)
        };
        let mut report = ComposeReport::new();
        report.add_warning(advisory("root.md", "first"));
        let mut child = ComposeReport::new();
        child.add_warning(advisory("child.md", "reworded"));
        report.merge(child);

        assert_eq!(report.warnings.len(), 1);
        assert_eq!(report.warnings[0].message, "first");
    }

    const N: usize = 1000;

    /// Complexity regression (spec Performance Posture): each root read costs
    /// O(1) identity work, so `N` distinct roots, each read three times across
    /// stages, stay linear. The prior vector scan did ~N²/2 comparisons.
    #[test]
    fn distinct_unknown_roots_do_linear_identity_work() {
        let mut report = ComposeReport::new();
        let before = identity_work();

        for stage in ["frontmatter", "interpolation", "condition"] {
            for index in 0..N {
                report.add_unknown_root_candidates(stage, vec![missing(&format!("root_{index}"))], |_| {
                    CandidateLocus::Document
                });
            }
        }

        let work = identity_work() - before;
        assert_eq!(report.unknown_root_candidates.len(), N);
        assert!(work <= 4 * N, "{work} identity probes for {N} distinct roots read 3 times");
    }

    /// `N` distinct coded warnings added one at a time, then `N` single-warning
    /// child reports merged in, each cost O(1) identity work.
    #[test]
    fn distinct_coded_warnings_do_linear_identity_work() {
        let mut report = ComposeReport::new();
        let children: Vec<ComposeReport> = (0..N)
            .map(|index| report_of("child.md", vec![root_warning(&format!("child_{index}"), "child")]))
            .collect();
        let before = identity_work();

        for index in 0..N {
            report.add_warning(root_warning(&format!("root_{index}"), "root"));
            report.add_warning(root_warning(&format!("root_{index}"), "repeat"));
        }
        for child in children {
            report.merge(child);
        }

        let work = identity_work() - before;
        assert_eq!(report.warnings.len(), 2 * N);
        assert!(work <= 6 * N, "{work} identity probes for {} warning insertions", 3 * N);
    }

    /// Hash-backed membership keeps the first read of each root, in first-read
    /// order and at its first locus, however the reads interleave.
    #[test]
    fn unknown_root_candidates_keep_first_read_order_and_locus() {
        let mut report = ComposeReport::new();
        for pass in 0..3 {
            let roots = (0..50).rev().map(|index| missing(&format!("r{}", (index * 7) % 50))).collect();
            report.add_unknown_root_candidates("interpolation", roots, |_| CandidateLocus::Line(pass + 1));
        }
        let mut child = ComposeReport::new();
        child.add_unknown_root_candidates("condition", vec![missing("r3"), missing("late")], |_| {
            CandidateLocus::Document
        });
        report.merge(child);

        let candidates = report.unknown_root_candidates.take();
        let expected: Vec<String> = (0..50)
            .rev()
            .map(|index| format!("r{}", (index * 7) % 50))
            .chain(["late".to_string()])
            .collect();
        let roots: Vec<&str> = candidates.iter().map(|candidate| candidate.root.as_str()).collect();
        assert_eq!(roots, expected);
        assert!(candidates[..50].iter().all(|candidate| candidate.locus == CandidateLocus::Line(1)));
        assert!(candidates[..50].iter().all(|candidate| candidate.stage == "interpolation"));
    }

    /// `warnings` is public, so it can change without `add_warning`: a direct
    /// push is indexed on the next add, and a shrunken vector is reindexed.
    #[test]
    fn the_warning_index_follows_direct_changes_to_warnings() {
        let mut report = ComposeReport::new();
        report.add_warning(root_warning("kept", "kept"));
        report.warnings.push(root_warning("pushed", "pushed"));
        report.add_warning(root_warning("pushed", "pushed again"));
        assert_eq!(report.warnings.len(), 2);

        report.warnings.clear();
        report.add_warning(root_warning("kept", "kept after clear"));
        assert_eq!(report.warnings.len(), 1);

        report.warnings = vec![root_warning("other", "other"), root_warning("kept", "moved")];
        report.add_warning(root_warning("kept", "moved again"));
        let messages: Vec<&str> = report.warnings.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(messages, ["other", "moved"]);
    }
}
