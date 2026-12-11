//! Process-wide counts of the file reads, content hashes, Markdown document
//! parses, schema-root enumerations, trigger-registry scans, and live-graph
//! path work DMLS performs, and of the editor work each message causes:
//! overlay builds, provider diagnostics runs, diagnostics refresh batches,
//! and publishes.
//!
//! A work counter, like [`crate::context::context_build_count`]: a test takes
//! [`work_counts`] before and after the code under test and asserts the delta
//! with [`WorkCounts::since`], for example that a cached lookup reads nothing.
//! The counts are process-wide, which nextest's process-per-test model keeps
//! private to one test.
//!
//! Every DMLS file read, content hash, document parse, schema-root directory
//! enumeration, and trigger-registry scan goes through [`read`],
//! [`read_to_string`], [`hash_bytes`], [`record_parse`], [`record_enumeration`],
//! and [`record_registry_scan`]. The path-derived work of a graph build is
//! counted where it happens: each [`WikiUniverse`](crate::wiki::WikiUniverse)
//! constructed, each document's wiki path facts
//! ([`WikiDoc::for_path`](crate::wiki::WikiDoc::for_path)), each portability
//! key computed, and each graph document table constructed. Not counted: reads the darkmatter library
//! performs on DMLS's behalf (a registry scan's payload resolution among
//! them, which is why scans are counted), and hashes that only build an
//! in-memory cache key.
//!
//! [`yaml_preparation_threads`] likewise names every thread a YAML document's
//! contract was prepared on ([`record_yaml_preparation`]).
//!
//! [`registry_scan_threads`] also names every thread a registry scan ran on,
//! so a test can show that none ran on the server's dispatch thread, and
//! [`peak_concurrent_registry_scans`] is the most scans ever in progress at
//! once, so a test can show that no two overlapped.
//!
//! Frontmatter typing work is counted where it is actually done, never where
//! a cached result is merely looked up: effective root assemblies
//! ([`record_root_assembly`]), merged views of union arms
//! ([`record_merged_shape`]), synthesized array-item definitions
//! ([`record_item_synthesis`]), scalar entries classified against the schema
//! ([`record_scalar_classification`]), whole-document typing walks
//! ([`record_typing_walk`]), and whole-document lifecycle stack-expression
//! walks ([`record_stack_walk`]). Each `$schema` target read for a hover
//! preview is [`record_schema_target_inspection`].
//!
//! [`record_definition_lookups`] starts recording the name of every recursive
//! definition an editor walk opens, read back with [`definition_lookups`], so
//! a test can show that completion and hover open only the definitions on the
//! cursor's path. Nothing is recorded until a test asks.

use std::io;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::ThreadId;

static READS: AtomicUsize = AtomicUsize::new(0);
static HASHES: AtomicUsize = AtomicUsize::new(0);
static PARSES: AtomicUsize = AtomicUsize::new(0);
static ENUMERATIONS: AtomicUsize = AtomicUsize::new(0);
static REGISTRY_SCANS: AtomicUsize = AtomicUsize::new(0);
static WIKI_UNIVERSES: AtomicUsize = AtomicUsize::new(0);
static WIKI_PATH_FACTS: AtomicUsize = AtomicUsize::new(0);
static WIKI_PORTABILITY_KEYS: AtomicUsize = AtomicUsize::new(0);
static DOCUMENT_TABLES: AtomicUsize = AtomicUsize::new(0);
static HOST_LOADS: AtomicUsize = AtomicUsize::new(0);
static HOST_PRESENTATIONS: AtomicUsize = AtomicUsize::new(0);
/// Distinct threads, so the set stays as small as the thread count.
static REGISTRY_SCAN_THREADS: Mutex<Vec<ThreadId>> = Mutex::new(Vec::new());
static REGISTRY_SCANS_IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
static REGISTRY_SCANS_PEAK: AtomicUsize = AtomicUsize::new(0);
static YAML_PREPARATIONS: AtomicUsize = AtomicUsize::new(0);
static YAML_PREPARATION_THREADS: Mutex<Vec<ThreadId>> = Mutex::new(Vec::new());
static ROOT_ASSEMBLIES: AtomicUsize = AtomicUsize::new(0);
static MERGED_SHAPES: AtomicUsize = AtomicUsize::new(0);
static ITEM_SYNTHESES: AtomicUsize = AtomicUsize::new(0);
static SCALAR_CLASSIFICATIONS: AtomicUsize = AtomicUsize::new(0);
static TYPING_WALKS: AtomicUsize = AtomicUsize::new(0);
static STACK_WALKS: AtomicUsize = AtomicUsize::new(0);
static SCHEMA_TARGET_INSPECTIONS: AtomicUsize = AtomicUsize::new(0);
static OVERLAY_BUILDS: AtomicUsize = AtomicUsize::new(0);
static PROVIDER_DIAGNOSTIC_RUNS: AtomicUsize = AtomicUsize::new(0);
static REFRESH_BATCHES: AtomicUsize = AtomicUsize::new(0);
static PUBLISHES: AtomicUsize = AtomicUsize::new(0);
static RECORDING_DEFINITION_LOOKUPS: AtomicBool = AtomicBool::new(false);
static DEFINITION_LOOKUPS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A snapshot of the process's work counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkCounts {
    /// File reads attempted, successful or not.
    pub reads: usize,
    /// Hashes of file or document content.
    pub hashes: usize,
    /// Markdown documents parsed into a document index.
    pub parses: usize,
    /// Schema-root directories listed.
    pub enumerations: usize,
    /// Trigger-registry scans (root classification and payload resolution).
    pub registry_scans: usize,
    /// YAML document contracts prepared (selection, schema resolution,
    /// validator compilation, file-reading kind checks, and a standalone
    /// schema's named types).
    pub yaml_preparations: usize,
    /// Effective frontmatter root shapes assembled.
    pub root_assemblies: usize,
    /// Merged views of several union arms built.
    pub merged_shapes: usize,
    /// Array-item definitions synthesized.
    pub item_syntheses: usize,
    /// Scalar frontmatter entries classified against the schema.
    pub scalar_classifications: usize,
    /// Whole-document frontmatter typing walks.
    pub typing_walks: usize,
    /// Whole-document lifecycle stack-expression walks.
    pub stack_walks: usize,
    /// Files a `$schema` reference selected, read and inspected for a hover
    /// preview.
    pub schema_target_inspections: usize,
    /// Wiki universes constructed.
    pub wiki_universes: usize,
    /// Wiki path facts (canonical logical path and owning root) computed.
    pub wiki_path_facts: usize,
    /// Portability keys computed.
    pub wiki_portability_keys: usize,
    /// Graph document tables constructed.
    pub document_tables: usize,
    /// Document overlays built, including for a document that has neither
    /// frontmatter nor a schema kind and so gets none.
    pub overlay_builds: usize,
    /// Runs of every provider's diagnostics over one document, whether to
    /// publish them, hover over one, or offer code actions for one.
    pub provider_diagnostic_runs: usize,
    /// Flushes of the pending diagnostics refresh, each over one or more
    /// documents. The refreshes a batch's own findings cause are part of it.
    pub refresh_batches: usize,
    /// `publishDiagnostics` notifications sent.
    pub publishes: usize,
}

impl WorkCounts {
    /// The work done between `earlier` and this snapshot.
    pub fn since(self, earlier: WorkCounts) -> WorkCounts {
        WorkCounts {
            reads: self.reads - earlier.reads,
            hashes: self.hashes - earlier.hashes,
            parses: self.parses - earlier.parses,
            enumerations: self.enumerations - earlier.enumerations,
            registry_scans: self.registry_scans - earlier.registry_scans,
            yaml_preparations: self.yaml_preparations - earlier.yaml_preparations,
            root_assemblies: self.root_assemblies - earlier.root_assemblies,
            merged_shapes: self.merged_shapes - earlier.merged_shapes,
            item_syntheses: self.item_syntheses - earlier.item_syntheses,
            scalar_classifications: self.scalar_classifications - earlier.scalar_classifications,
            typing_walks: self.typing_walks - earlier.typing_walks,
            stack_walks: self.stack_walks - earlier.stack_walks,
            schema_target_inspections: self.schema_target_inspections - earlier.schema_target_inspections,
            wiki_universes: self.wiki_universes - earlier.wiki_universes,
            wiki_path_facts: self.wiki_path_facts - earlier.wiki_path_facts,
            wiki_portability_keys: self.wiki_portability_keys - earlier.wiki_portability_keys,
            document_tables: self.document_tables - earlier.document_tables,
            overlay_builds: self.overlay_builds - earlier.overlay_builds,
            provider_diagnostic_runs: self.provider_diagnostic_runs - earlier.provider_diagnostic_runs,
            refresh_batches: self.refresh_batches - earlier.refresh_batches,
            publishes: self.publishes - earlier.publishes,
        }
    }

    /// The sum of two counts.
    pub fn plus(self, other: WorkCounts) -> WorkCounts {
        WorkCounts {
            reads: self.reads + other.reads,
            hashes: self.hashes + other.hashes,
            parses: self.parses + other.parses,
            enumerations: self.enumerations + other.enumerations,
            registry_scans: self.registry_scans + other.registry_scans,
            yaml_preparations: self.yaml_preparations + other.yaml_preparations,
            root_assemblies: self.root_assemblies + other.root_assemblies,
            merged_shapes: self.merged_shapes + other.merged_shapes,
            item_syntheses: self.item_syntheses + other.item_syntheses,
            scalar_classifications: self.scalar_classifications + other.scalar_classifications,
            typing_walks: self.typing_walks + other.typing_walks,
            stack_walks: self.stack_walks + other.stack_walks,
            schema_target_inspections: self.schema_target_inspections + other.schema_target_inspections,
            wiki_universes: self.wiki_universes + other.wiki_universes,
            wiki_path_facts: self.wiki_path_facts + other.wiki_path_facts,
            wiki_portability_keys: self.wiki_portability_keys + other.wiki_portability_keys,
            document_tables: self.document_tables + other.document_tables,
            overlay_builds: self.overlay_builds + other.overlay_builds,
            provider_diagnostic_runs: self.provider_diagnostic_runs + other.provider_diagnostic_runs,
            refresh_batches: self.refresh_batches + other.refresh_batches,
            publishes: self.publishes + other.publishes,
        }
    }
}

/// The counters' current values.
pub fn work_counts() -> WorkCounts {
    WorkCounts {
        reads: READS.load(Ordering::SeqCst),
        hashes: HASHES.load(Ordering::SeqCst),
        parses: PARSES.load(Ordering::SeqCst),
        enumerations: ENUMERATIONS.load(Ordering::SeqCst),
        registry_scans: REGISTRY_SCANS.load(Ordering::SeqCst),
        yaml_preparations: YAML_PREPARATIONS.load(Ordering::SeqCst),
        root_assemblies: ROOT_ASSEMBLIES.load(Ordering::SeqCst),
        merged_shapes: MERGED_SHAPES.load(Ordering::SeqCst),
        item_syntheses: ITEM_SYNTHESES.load(Ordering::SeqCst),
        scalar_classifications: SCALAR_CLASSIFICATIONS.load(Ordering::SeqCst),
        typing_walks: TYPING_WALKS.load(Ordering::SeqCst),
        stack_walks: STACK_WALKS.load(Ordering::SeqCst),
        schema_target_inspections: SCHEMA_TARGET_INSPECTIONS.load(Ordering::SeqCst),
        wiki_universes: WIKI_UNIVERSES.load(Ordering::SeqCst),
        wiki_path_facts: WIKI_PATH_FACTS.load(Ordering::SeqCst),
        wiki_portability_keys: WIKI_PORTABILITY_KEYS.load(Ordering::SeqCst),
        document_tables: DOCUMENT_TABLES.load(Ordering::SeqCst),
        overlay_builds: OVERLAY_BUILDS.load(Ordering::SeqCst),
        provider_diagnostic_runs: PROVIDER_DIAGNOSTIC_RUNS.load(Ordering::SeqCst),
        refresh_batches: REFRESH_BATCHES.load(Ordering::SeqCst),
        publishes: PUBLISHES.load(Ordering::SeqCst),
    }
}

/// [`std::fs::read`], counted.
pub(crate) fn read(path: &Path) -> io::Result<Vec<u8>> {
    READS.fetch_add(1, Ordering::SeqCst);
    std::fs::read(path)
}

/// [`std::fs::read_to_string`], counted.
pub(crate) fn read_to_string(path: &Path) -> io::Result<String> {
    READS.fetch_add(1, Ordering::SeqCst);
    std::fs::read_to_string(path)
}

/// [`biscuit_hash::xx_hash_bytes`], counted.
pub(crate) fn hash_bytes(bytes: &[u8]) -> u64 {
    HASHES.fetch_add(1, Ordering::SeqCst);
    biscuit_hash::xx_hash_bytes(bytes)
}

/// Counts one Markdown document parse.
pub(crate) fn record_parse() {
    PARSES.fetch_add(1, Ordering::SeqCst);
}

/// Counts one schema-root directory listing.
pub(crate) fn record_enumeration() {
    ENUMERATIONS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one effective frontmatter root assembly.
pub(crate) fn record_root_assembly() {
    ROOT_ASSEMBLIES.fetch_add(1, Ordering::SeqCst);
}

/// Counts one merged view of union arms built.
pub(crate) fn record_merged_shape() {
    MERGED_SHAPES.fetch_add(1, Ordering::SeqCst);
}

/// Counts one synthesized array-item definition.
pub(crate) fn record_item_synthesis() {
    ITEM_SYNTHESES.fetch_add(1, Ordering::SeqCst);
}

/// Counts one scalar entry classified against the schema.
pub(crate) fn record_scalar_classification() {
    SCALAR_CLASSIFICATIONS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one whole-document frontmatter typing walk.
pub(crate) fn record_typing_walk() {
    TYPING_WALKS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one whole-document lifecycle stack-expression walk.
pub(crate) fn record_stack_walk() {
    STACK_WALKS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one schema target read and inspected for its hover preview.
pub(crate) fn record_schema_target_inspection() {
    SCHEMA_TARGET_INSPECTIONS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one wiki universe constructed.
pub(crate) fn record_wiki_universe() {
    WIKI_UNIVERSES.fetch_add(1, Ordering::SeqCst);
}

/// Counts one document's wiki path facts computed.
pub(crate) fn record_wiki_path_facts() {
    WIKI_PATH_FACTS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one portability key computed.
pub(crate) fn record_wiki_portability_key() {
    WIKI_PORTABILITY_KEYS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one graph document table constructed.
pub(crate) fn record_document_table() {
    DOCUMENT_TABLES.fetch_add(1, Ordering::SeqCst);
}

/// Counts one document overlay build.
pub(crate) fn record_overlay_build() {
    OVERLAY_BUILDS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one run of every provider's diagnostics over a document.
pub(crate) fn record_provider_diagnostic_run() {
    PROVIDER_DIAGNOSTIC_RUNS.fetch_add(1, Ordering::SeqCst);
}

/// Counts one diagnostics refresh batch.
pub(crate) fn record_refresh_batch() {
    REFRESH_BATCHES.fetch_add(1, Ordering::SeqCst);
}

/// Counts one `publishDiagnostics` notification sent.
pub(crate) fn record_publish() {
    PUBLISHES.fetch_add(1, Ordering::SeqCst);
}

/// A trigger-registry scan in progress, counted as in flight until dropped.
pub(crate) struct RegistryScan(());

impl Drop for RegistryScan {
    fn drop(&mut self) {
        REGISTRY_SCANS_IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Counts one trigger-registry scan and the thread it runs on. The scan is
/// in flight until the returned guard is dropped.
pub(crate) fn record_registry_scan() -> RegistryScan {
    let thread = std::thread::current().id();
    {
        let mut threads = REGISTRY_SCAN_THREADS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !threads.contains(&thread) {
            threads.push(thread);
        }
    }
    REGISTRY_SCANS.fetch_add(1, Ordering::SeqCst);
    let in_flight = REGISTRY_SCANS_IN_FLIGHT.fetch_add(1, Ordering::SeqCst) + 1;
    REGISTRY_SCANS_PEAK.fetch_max(in_flight, Ordering::SeqCst);
    RegistryScan(())
}

/// Counts one host-registration load of a configuration.
pub(crate) fn record_host_load() {
    HOST_LOADS.fetch_add(1, Ordering::SeqCst);
}

/// Host-registration loads run so far, each one configuration's passive
/// load and the hashing of what it read.
pub fn host_loads() -> usize {
    HOST_LOADS.load(Ordering::SeqCst)
}

/// Counts one preparation of a configuration's host presentation.
pub(crate) fn record_host_presentation() {
    HOST_PRESENTATIONS.fetch_add(1, Ordering::SeqCst);
}

/// Preparations of registered hosts' editor presentation run so far, each
/// over one configuration's loaded registrations.
pub fn host_presentations() -> usize {
    HOST_PRESENTATIONS.load(Ordering::SeqCst)
}

/// The most trigger-registry scans ever in progress at once.
pub fn peak_concurrent_registry_scans() -> usize {
    REGISTRY_SCANS_PEAK.load(Ordering::SeqCst)
}

/// Every thread a trigger-registry scan has run on, in first-scan order.
pub fn registry_scan_threads() -> Vec<ThreadId> {
    REGISTRY_SCAN_THREADS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// Counts one YAML document contract preparation and the thread it runs on.
pub(crate) fn record_yaml_preparation() {
    let thread = std::thread::current().id();
    let mut threads = YAML_PREPARATION_THREADS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !threads.contains(&thread) {
        threads.push(thread);
    }
    YAML_PREPARATIONS.fetch_add(1, Ordering::SeqCst);
}

/// Every thread a YAML document contract preparation has run on, in
/// first-preparation order.
pub fn yaml_preparation_threads() -> Vec<ThreadId> {
    YAML_PREPARATION_THREADS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// Clears the definition-lookup record and starts recording every lookup,
/// on any thread, until [`definition_lookups`] is read.
pub fn record_definition_lookups() {
    DEFINITION_LOOKUPS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    RECORDING_DEFINITION_LOOKUPS.store(true, Ordering::SeqCst);
}

/// Stops recording and returns the name of each definition looked up since
/// [`record_definition_lookups`], in lookup order.
pub fn definition_lookups() -> Vec<String> {
    RECORDING_DEFINITION_LOOKUPS.store(false, Ordering::SeqCst);
    std::mem::take(&mut *DEFINITION_LOOKUPS.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// Records one recursive-definition lookup while a test is recording.
pub(crate) fn note_definition_lookup(key: &simplified_schema::DefKey) {
    if RECORDING_DEFINITION_LOOKUPS.load(Ordering::Relaxed) {
        DEFINITION_LOOKUPS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(key.name.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_helper_counts_its_own_work() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.md");
        std::fs::write(&file, "# A\n").unwrap();
        let before = work_counts();
        let bytes = read(&file).unwrap();
        let _ = read_to_string(&dir.path().join("missing.md"));
        assert_eq!(hash_bytes(&bytes), biscuit_hash::xx_hash_bytes(b"# A\n"));
        record_parse();
        record_enumeration();
        drop(record_registry_scan());
        record_root_assembly();
        record_merged_shape();
        record_item_synthesis();
        record_scalar_classification();
        record_typing_walk();
        record_stack_walk();
        record_schema_target_inspection();
        record_wiki_universe();
        record_wiki_path_facts();
        record_wiki_path_facts();
        record_wiki_portability_key();
        record_document_table();
        record_yaml_preparation();
        // A different count each, so one counter cannot stand in for another.
        record_overlay_build();
        for _ in 0..2 {
            record_provider_diagnostic_run();
        }
        for _ in 0..3 {
            record_refresh_batch();
        }
        for _ in 0..4 {
            record_publish();
        }
        let middle = work_counts();
        let one = WorkCounts {
            reads: 2,
            hashes: 1,
            parses: 1,
            enumerations: 1,
            registry_scans: 1,
            yaml_preparations: 1,
            root_assemblies: 1,
            merged_shapes: 1,
            item_syntheses: 1,
            scalar_classifications: 1,
            typing_walks: 1,
            stack_walks: 1,
            schema_target_inspections: 1,
            wiki_universes: 1,
            wiki_path_facts: 2,
            wiki_portability_keys: 1,
            document_tables: 1,
            overlay_builds: 1,
            provider_diagnostic_runs: 2,
            refresh_batches: 3,
            publishes: 4,
        };
        assert_eq!(middle.since(before), one);
        assert_eq!(one.plus(one).since(one), one);
        // A later snapshot subtracts only what happened after `middle`.
        record_wiki_portability_key();
        record_document_table();
        assert_eq!(
            work_counts().since(middle),
            WorkCounts { wiki_portability_keys: 1, document_tables: 1, ..WorkCounts::default() }
        );
    }
}
