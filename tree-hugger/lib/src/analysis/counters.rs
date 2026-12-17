//! Process-wide counts of expensive analysis work, so tests can prove work
//! was skipped (for example, that a symbol listing ran no diagnostics)
//! without measuring time.
//!
//! The counts are atomics, not thread-locals, so work done on any thread
//! (including rayon workers) is counted. They only ever grow: compare two
//! [`work_counters`] snapshots with [`WorkCounters::since`].

use std::sync::atomic::{AtomicU64, Ordering};

static DIAGNOSTICS_RUNS: AtomicU64 = AtomicU64::new(0);
static PARSER_CONSTRUCTIONS: AtomicU64 = AtomicU64::new(0);
static DEFINITION_CAPTURES: AtomicU64 = AtomicU64::new(0);
static SHARED_CONTEXT_STEPS: AtomicU64 = AtomicU64::new(0);
static RELATION_LINKS: AtomicU64 = AtomicU64::new(0);
static COMPLEXITY_WALKS: AtomicU64 = AtomicU64::new(0);
static REFERENCE_CAPTURES: AtomicU64 = AtomicU64::new(0);
static OCCURRENCE_RESOLUTIONS: AtomicU64 = AtomicU64::new(0);
static REEXPORT_EXTRACTIONS: AtomicU64 = AtomicU64::new(0);
static BASE_SOURCE_READS: AtomicU64 = AtomicU64::new(0);
static BASE_INVENTORY_WALKS: AtomicU64 = AtomicU64::new(0);
static CURRENT_COMPARISON_CAPTURES: AtomicU64 = AtomicU64::new(0);
static INVENTORY_SOURCE_READS: AtomicU64 = AtomicU64::new(0);
static LIVE_CONFIG_READS: AtomicU64 = AtomicU64::new(0);
static MANIFEST_READS: AtomicU64 = AtomicU64::new(0);
static INDEX_REBUILDS: AtomicU64 = AtomicU64::new(0);
static NAME_INDEX_FALLBACKS: AtomicU64 = AtomicU64::new(0);
static PACKAGE_OCCURRENCE_LOADS: AtomicU64 = AtomicU64::new(0);
static NAME_MATCH_QUERIES: AtomicU64 = AtomicU64::new(0);
static NAME_LOOKUP_KEYS_CHECKED: AtomicU64 = AtomicU64::new(0);
static PACKAGE_EVIDENCE_INDEX_ENTRIES: AtomicU64 = AtomicU64::new(0);
static PACKAGE_EVIDENCE_MATCH_ENTRIES: AtomicU64 = AtomicU64::new(0);
static PACKAGE_SEARCH_SEEDS: AtomicU64 = AtomicU64::new(0);
static CHANGED_BASE_PINS: AtomicU64 = AtomicU64::new(0);

/// A snapshot of the process-wide work counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkCounters {
    /// Lint diagnostic runs (pattern and semantic rules over one file), by
    /// the diagnostics pass or a direct `lint_diagnostics` /
    /// `try_lint_diagnostics` / `try_diagnostics` call.
    pub diagnostics_runs: u64,
    /// Tree-sitter parsers constructed to parse a source file.
    pub parser_constructions: u64,
    /// Executions of a file's definition (locals) query.
    pub definition_captures: u64,
    /// Nodes and entries visited while deriving context that a file's or a
    /// module's declarations share (the file-level namespace in force, the
    /// preceding sibling-scoped container or access section, inner
    /// `#![cfg(test)]` attributes, same-file traits, `static` prototypes,
    /// package segments, same-file owners and members, the records a
    /// member's container or an export's target resolves to, and the records
    /// a god-file container call-out reads), counting both building that
    /// context and each declaration's lookup in it. Relation resolution
    /// also counts each lookup segment, candidate visited, inline-namespace
    /// step, member-range comparison and written-target insertion, plus
    /// generic parameter reads, name-set/index construction and bound-subject
    /// lookup. It grows with declarations, written paths and parameter lists,
    /// including those on unselected or record-less owners; a per-declaration
    /// rescan of the file or module shows up here as quadratic growth.
    pub shared_context_steps: u64,
    /// Runs of a file's relation linker, which builds the file's declaration
    /// index and, in Rust, walks its impls. One analysis runs it once,
    /// however many records it selects.
    pub relation_links: u64,
    /// Callable bodies walked to count `metrics.cyclomatic`: one per
    /// measured callable of a language with counting rules, and none for a
    /// query without metrics or a language without rules.
    pub complexity_walks: u64,
    /// Executions of a file's references query. One analysis runs it at
    /// most once, for the occurrences and the diagnostics together, and not
    /// at all without references or diagnostics.
    pub reference_captures: u64,
    /// Resolutions of a file's reference occurrences (scope tree, lookup,
    /// coverage): one per analysis that binds references, from which the
    /// reference edges and recursion are both read.
    pub occurrence_resolutions: u64,
    /// Extractions of a file's re-export report: one per analysis that
    /// requires `Capability::Reexports`, none otherwise.
    pub reexport_extractions: u64,
    /// Source entries read from a changed request's pinned base commit: one
    /// per candidate path whose committed entry was loaded. Ignore files read
    /// to decide a deleted path's eligibility are not counted.
    pub base_source_reads: u64,
    /// Metadata walks over a base commit's tree to inventory a package
    /// scope. Changed-source capture never walks one.
    pub base_inventory_walks: u64,
    /// On-disk source files read for a changed comparison: one per distinct
    /// file identity, however many changed paths alias it.
    pub current_comparison_captures: u64,
    /// On-disk sources a package inventory read itself: one per listed path
    /// its caller supplied no capture for (bytes or a read failure). With
    /// [`Self::current_comparison_captures`], [`Self::live_config_reads`]
    /// and [`Self::manifest_reads`], the disk content reads of one
    /// blast-radius run.
    pub inventory_source_reads: u64,
    /// On-disk configuration files (`PackageConfig::read_live`) read by
    /// themselves: one per file the inventory's source reads did not
    /// supply. A configuration file the inventory lists as a source
    /// (`Package.swift`) shares that source's one read and is not counted
    /// here.
    pub live_config_reads: u64,
    /// On-disk manifests whose contents package discovery read to classify
    /// a directory: only a `Cargo.toml` or `package.json`, whose contents
    /// decide whether it is workspace-only. Every other manifest is a
    /// presence-only marker, detected by metadata.
    pub manifest_reads: u64,
    /// Cache name indexes (projections) rebuilt from a stored analysis's
    /// verified sections because their marker was not trusted: one per
    /// projection per analysis.
    pub index_rebuilds: u64,
    /// Package search candidates whose stored use-name or import-name index
    /// could not answer (no stored analysis, or an untrusted index), so the
    /// file was analyzed rather than excluded by name.
    pub name_index_fallbacks: u64,
    /// Files a package search loaded with their occurrences (from the cache
    /// or by analysis): one per search candidate and per file whose
    /// outgoing targets were asked for, on either side. Judging a target,
    /// a route hop or a consulted source loads none.
    pub package_occurrence_loads: u64,
    /// Executions of a set-based statement matching requested names against
    /// a name index: one per projection per batch of trusted keys and batch
    /// of names. Adding requested names adds batches, never per-name
    /// statements.
    pub name_match_queries: u64,
    /// Distinct analysis keys whose name-index trust a name lookup
    /// evaluated: one per distinct key per lookup request, however many
    /// sources share the key or names are requested.
    pub name_lookup_keys_checked: u64,
    /// Entries a package search examined while indexing an eligible file's
    /// evidence by name (imports, module-bound locals, impl clauses,
    /// declared relations and occurrences), counting rejected entries. It
    /// grows with the files' evidence, not with the number of seeds.
    pub package_evidence_index_entries: u64,
    /// Entries a package search visited while matching seeds to an indexed
    /// file's evidence: alias-origin probes, populated evidence groups and
    /// their entries, and occurrences read for a bounded context check. A
    /// whole-collection scan per seed shows up here as growth with the
    /// number of seeds.
    pub package_evidence_match_entries: u64,
    /// Declarations a package search looked up the references of: one per
    /// declaration per search level. A declaration that several changes, or
    /// both the dependent and the test search, reach at one level counts once.
    pub package_search_seeds: u64,
    /// Changed observations that pinned a base: one Git base resolution and
    /// status walk each. A report reads one pinned base, so it counts one.
    pub changed_base_pins: u64,
}

impl WorkCounters {
    /// The work done between `earlier` and this snapshot.
    pub fn since(self, earlier: WorkCounters) -> WorkCounters {
        WorkCounters {
            diagnostics_runs: self.diagnostics_runs - earlier.diagnostics_runs,
            parser_constructions: self.parser_constructions - earlier.parser_constructions,
            definition_captures: self.definition_captures - earlier.definition_captures,
            shared_context_steps: self.shared_context_steps - earlier.shared_context_steps,
            relation_links: self.relation_links - earlier.relation_links,
            complexity_walks: self.complexity_walks - earlier.complexity_walks,
            reference_captures: self.reference_captures - earlier.reference_captures,
            occurrence_resolutions: self.occurrence_resolutions - earlier.occurrence_resolutions,
            reexport_extractions: self.reexport_extractions - earlier.reexport_extractions,
            base_source_reads: self.base_source_reads - earlier.base_source_reads,
            base_inventory_walks: self.base_inventory_walks - earlier.base_inventory_walks,
            current_comparison_captures: self.current_comparison_captures
                - earlier.current_comparison_captures,
            inventory_source_reads: self.inventory_source_reads - earlier.inventory_source_reads,
            live_config_reads: self.live_config_reads - earlier.live_config_reads,
            manifest_reads: self.manifest_reads - earlier.manifest_reads,
            index_rebuilds: self.index_rebuilds - earlier.index_rebuilds,
            name_index_fallbacks: self.name_index_fallbacks - earlier.name_index_fallbacks,
            package_occurrence_loads: self.package_occurrence_loads - earlier.package_occurrence_loads,
            name_match_queries: self.name_match_queries - earlier.name_match_queries,
            name_lookup_keys_checked: self.name_lookup_keys_checked - earlier.name_lookup_keys_checked,
            package_evidence_index_entries: self.package_evidence_index_entries
                - earlier.package_evidence_index_entries,
            package_evidence_match_entries: self.package_evidence_match_entries
                - earlier.package_evidence_match_entries,
            package_search_seeds: self.package_search_seeds - earlier.package_search_seeds,
            changed_base_pins: self.changed_base_pins - earlier.changed_base_pins,
        }
    }
}

/// The current process-wide work counts.
///
/// ## Notes
///
/// The counts are shared by every caller in the process; a test reading a
/// delta must not run other analyses concurrently in the same process
/// (nextest runs each test in its own process).
pub fn work_counters() -> WorkCounters {
    WorkCounters {
        diagnostics_runs: DIAGNOSTICS_RUNS.load(Ordering::Relaxed),
        parser_constructions: PARSER_CONSTRUCTIONS.load(Ordering::Relaxed),
        definition_captures: DEFINITION_CAPTURES.load(Ordering::Relaxed),
        shared_context_steps: SHARED_CONTEXT_STEPS.load(Ordering::Relaxed),
        relation_links: RELATION_LINKS.load(Ordering::Relaxed),
        complexity_walks: COMPLEXITY_WALKS.load(Ordering::Relaxed),
        reference_captures: REFERENCE_CAPTURES.load(Ordering::Relaxed),
        occurrence_resolutions: OCCURRENCE_RESOLUTIONS.load(Ordering::Relaxed),
        reexport_extractions: REEXPORT_EXTRACTIONS.load(Ordering::Relaxed),
        base_source_reads: BASE_SOURCE_READS.load(Ordering::Relaxed),
        base_inventory_walks: BASE_INVENTORY_WALKS.load(Ordering::Relaxed),
        current_comparison_captures: CURRENT_COMPARISON_CAPTURES.load(Ordering::Relaxed),
        inventory_source_reads: INVENTORY_SOURCE_READS.load(Ordering::Relaxed),
        live_config_reads: LIVE_CONFIG_READS.load(Ordering::Relaxed),
        manifest_reads: MANIFEST_READS.load(Ordering::Relaxed),
        index_rebuilds: INDEX_REBUILDS.load(Ordering::Relaxed),
        name_index_fallbacks: NAME_INDEX_FALLBACKS.load(Ordering::Relaxed),
        package_occurrence_loads: PACKAGE_OCCURRENCE_LOADS.load(Ordering::Relaxed),
        name_match_queries: NAME_MATCH_QUERIES.load(Ordering::Relaxed),
        name_lookup_keys_checked: NAME_LOOKUP_KEYS_CHECKED.load(Ordering::Relaxed),
        package_evidence_index_entries: PACKAGE_EVIDENCE_INDEX_ENTRIES.load(Ordering::Relaxed),
        package_evidence_match_entries: PACKAGE_EVIDENCE_MATCH_ENTRIES.load(Ordering::Relaxed),
        package_search_seeds: PACKAGE_SEARCH_SEEDS.load(Ordering::Relaxed),
        changed_base_pins: CHANGED_BASE_PINS.load(Ordering::Relaxed),
    }
}

pub(crate) fn count_diagnostics_run() {
    DIAGNOSTICS_RUNS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_parser_construction() {
    PARSER_CONSTRUCTIONS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_definition_capture() {
    DEFINITION_CAPTURES.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_shared_context_steps(steps: usize) {
    SHARED_CONTEXT_STEPS.fetch_add(steps as u64, Ordering::Relaxed);
}

pub(crate) fn count_relation_link() {
    RELATION_LINKS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_complexity_walk() {
    COMPLEXITY_WALKS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_reference_capture() {
    REFERENCE_CAPTURES.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_occurrence_resolution() {
    OCCURRENCE_RESOLUTIONS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_reexport_extraction() {
    REEXPORT_EXTRACTIONS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_base_source_read() {
    BASE_SOURCE_READS.fetch_add(1, Ordering::Relaxed);
}

// No base inventory walk exists yet; the package inventory that needs one counts it here.
#[allow(dead_code)]
pub(crate) fn count_base_inventory_walk() {
    BASE_INVENTORY_WALKS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_current_comparison_capture() {
    CURRENT_COMPARISON_CAPTURES.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_inventory_source_read() {
    INVENTORY_SOURCE_READS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_live_config_read() {
    LIVE_CONFIG_READS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_manifest_read() {
    MANIFEST_READS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_index_rebuilds(projections: usize) {
    INDEX_REBUILDS.fetch_add(projections as u64, Ordering::Relaxed);
}

pub(crate) fn count_name_index_fallbacks(files: usize) {
    NAME_INDEX_FALLBACKS.fetch_add(files as u64, Ordering::Relaxed);
}

pub(crate) fn count_package_occurrence_loads(files: usize) {
    PACKAGE_OCCURRENCE_LOADS.fetch_add(files as u64, Ordering::Relaxed);
}

pub(crate) fn count_name_match_queries(statements: usize) {
    NAME_MATCH_QUERIES.fetch_add(statements as u64, Ordering::Relaxed);
}

pub(crate) fn count_name_lookup_keys_checked(keys: usize) {
    NAME_LOOKUP_KEYS_CHECKED.fetch_add(keys as u64, Ordering::Relaxed);
}

pub(crate) fn count_package_evidence_index_entries(entries: usize) {
    PACKAGE_EVIDENCE_INDEX_ENTRIES.fetch_add(entries as u64, Ordering::Relaxed);
}

pub(crate) fn count_package_evidence_match_entries(entries: usize) {
    PACKAGE_EVIDENCE_MATCH_ENTRIES.fetch_add(entries as u64, Ordering::Relaxed);
}

pub(crate) fn count_package_search_seeds(seeds: usize) {
    PACKAGE_SEARCH_SEEDS.fetch_add(seeds as u64, Ordering::Relaxed);
}

pub(crate) fn count_changed_base_pin() {
    CHANGED_BASE_PINS.fetch_add(1, Ordering::Relaxed);
}
