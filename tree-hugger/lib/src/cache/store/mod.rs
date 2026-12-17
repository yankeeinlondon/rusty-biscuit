//! The Tree Hugger database: one SQLite file (write-ahead logging) holding
//! content-addressed analyses as independent sections, the index tables
//! derived from them, and the observed path-to-analysis mappings of each
//! scanned scope. `docs/cache-design.md` describes the design.
//!
//! One [`Store`] per opened path per process: a cloned handle shares its
//! single reader and single writer thread. Reads of up to
//! [`BATCH_LIMIT`] analyses share one short read transaction and return
//! owned row bytes; decoding and validation happen on the caller's thread.
//! Writes of up to [`BATCH_LIMIT`] bundles share one `BEGIN IMMEDIATE`
//! transaction; each bundle is merged against the latest stored coverage
//! inside that transaction and acknowledged with its own outcome.
//!
//! Maintenance is inventory-backed: [`Store::reconcile_scope`] replaces a
//! scope's path mappings only when no other run reconciled it since
//! [`Store::begin_scope`], and [`Store::collect_if_due`] removes missing or
//! idle roots and unreferenced idle analyses at most once a day.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::file::query::Capability;
use crate::shared::{ProgrammingLanguage, SymbolKindV2};

use super::storage::Frame;

mod reader;
mod schema;
mod writer;

pub(crate) use schema::Projection;

/// SQLite `application_id` of a Tree Hugger database (`HUG1`).
pub(crate) const APPLICATION_ID: i32 = 0x4855_4731;
/// The database layout (`PRAGMA user_version`). Another value is refused and
/// the file left untouched.
pub(crate) const LAYOUT_VERSION: i32 = 1;
/// How long a statement waits for another connection's lock.
pub(crate) const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(250);
/// The most analyses one read transaction or bundles one write transaction
/// serves.
pub(crate) const BATCH_LIMIT: usize = 64;

/// A section of an analysis. The discriminant is the stored code and never
/// changes meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionKind {
    /// Item and member declaration records.
    Items = 1,
    /// Local declaration records.
    Locals = 2,
    /// Import, export and re-export records.
    Imports = 3,
    /// Reference occurrences and region coverage.
    Occurrences = 4,
    /// Lint and syntax diagnostics.
    Diagnostics = 5,
    /// Comparison fingerprints and attributed ranges.
    Comparison = 6,
    /// Each record's documentation.
    Docs = 7,
    /// Each record's metrics facet.
    Metrics = 8,
    /// The repository files the source reads by a path it spells.
    InputReads = 9,
}

impl SectionKind {
    pub(crate) const ALL: [SectionKind; 9] = [
        SectionKind::Items,
        SectionKind::Locals,
        SectionKind::Imports,
        SectionKind::Occurrences,
        SectionKind::Diagnostics,
        SectionKind::Comparison,
        SectionKind::Docs,
        SectionKind::Metrics,
        SectionKind::InputReads,
    ];

    pub(crate) fn code(self) -> i64 {
        self as i64
    }
}

/// A content-addressed analysis key: the BLAKE3 digest of the source bytes
/// and every input that decides the stored analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AnalysisKey(pub(crate) [u8; 32]);

impl AnalysisKey {
    pub(crate) fn to_hex(self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub(crate) fn from_hex(text: &str) -> Option<Self> {
        if text.len() != 64 {
            return None;
        }
        let mut bytes = [0u8; 32];
        for (index, slot) in bytes.iter_mut().enumerate() {
            *slot = u8::from_str_radix(text.get(index * 2..index * 2 + 2)?, 16).ok()?;
        }
        Some(Self(bytes))
    }
}

/// What a stored analysis covers: the kinds (`None` = every kind), the
/// completed capabilities (closed under prerequisites) and, exactly when
/// `Diagnostics` is completed, the diagnostics fingerprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Coverage {
    pub(crate) kinds: Option<BTreeSet<SymbolKindV2>>,
    pub(crate) capabilities: BTreeSet<Capability>,
    pub(crate) diagnostics_fingerprint: Option<String>,
}

/// How `stored` relates to `written`, the coverage a writer brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoverageOrder {
    /// The stored analysis already covers everything written.
    StoredCovers,
    /// The written analysis covers everything stored.
    WrittenCovers,
    /// Neither covers the other.
    Incomparable,
}

impl Coverage {
    /// Compares two coverages. Diagnostics made under a different
    /// fingerprint count as not covered.
    pub(crate) fn order(stored: &Coverage, written: &Coverage) -> CoverageOrder {
        let mut stored_capabilities = stored.capabilities.clone();
        // Only a writer that brings diagnostics can make stored ones stale: a
        // write without diagnostics must not displace them.
        if written.capabilities.contains(&Capability::Diagnostics)
            && stored.diagnostics_fingerprint != written.diagnostics_fingerprint
        {
            stored_capabilities.remove(&Capability::Diagnostics);
        }
        let stored_covers = kinds_cover(stored.kinds.as_ref(), written.kinds.as_ref())
            && written.capabilities.is_subset(&stored_capabilities);
        if stored_covers {
            return CoverageOrder::StoredCovers;
        }
        let written_covers = kinds_cover(written.kinds.as_ref(), stored.kinds.as_ref())
            && stored_capabilities.is_subset(&written.capabilities);
        if written_covers {
            CoverageOrder::WrittenCovers
        } else {
            CoverageOrder::Incomparable
        }
    }

    /// The stored form of the coverage, which [`Coverage::decode`] reads.
    pub(crate) fn encode(&self) -> Vec<u8> {
        let stored = StoredCoverage {
            kinds: self.kinds.as_ref().map(|kinds| kinds.iter().copied().collect()),
            capabilities: self.capabilities.iter().copied().collect(),
            diagnostics_fingerprint: self.diagnostics_fingerprint.clone(),
        };
        // Serializing owned lists, strings and unit enums into a vector
        // cannot fail.
        postcard::to_allocvec(&stored).expect("coverage encodes")
    }

    /// Reads [`Coverage::encode`]'s form, refusing any shape `encode` never
    /// writes: trailing bytes, unordered or repeated lists, an empty kind list,
    /// capabilities not closed under prerequisites, capabilities without the
    /// documentation and imports every analysis holds, or a diagnostics
    /// fingerprint without the diagnostics capability (or the reverse).
    pub(crate) fn decode(bytes: &[u8]) -> Result<Coverage, String> {
        let (stored, rest) = postcard::take_from_bytes::<StoredCoverage>(bytes)
            .map_err(|error| format!("undecodable coverage: {error}"))?;
        if !rest.is_empty() {
            return Err("trailing bytes after the coverage".to_owned());
        }
        if !strictly_ascending(&stored.capabilities) {
            return Err("capabilities are not in strictly ascending order".to_owned());
        }
        let kinds = match stored.kinds {
            None => None,
            Some(kinds) if kinds.is_empty() => return Err("an empty kind list".to_owned()),
            Some(kinds) if !strictly_ascending(&kinds) => {
                return Err("kinds are not in strictly ascending order".to_owned());
            }
            Some(kinds) => Some(kinds.into_iter().collect::<BTreeSet<_>>()),
        };
        let capabilities: BTreeSet<Capability> = stored.capabilities.into_iter().collect();
        let closed = crate::file::query::SymbolQuery::new()
            .capabilities(capabilities.iter().copied())
            .capability_set()
            .clone();
        if closed != capabilities {
            return Err("capabilities are not closed under their prerequisites".to_owned());
        }
        if !capabilities.contains(&Capability::Documentation) || !capabilities.contains(&Capability::Imports) {
            return Err("capabilities without the documentation and imports every analysis holds".to_owned());
        }
        if capabilities.contains(&Capability::Diagnostics) != stored.diagnostics_fingerprint.is_some() {
            return Err("a diagnostics fingerprint must accompany exactly the diagnostics capability".to_owned());
        }
        Ok(Coverage {
            kinds,
            capabilities,
            diagnostics_fingerprint: stored.diagnostics_fingerprint,
        })
    }
}

/// The positional stored form of [`Coverage`]. Postcard writes enum variants
/// by index, so reordering `SymbolKindV2` or `Capability` variants changes
/// the meaning of stored coverage and needs a new [`LAYOUT_VERSION`].
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct StoredCoverage {
    pub(crate) kinds: Option<Vec<SymbolKindV2>>,
    pub(crate) capabilities: Vec<Capability>,
    pub(crate) diagnostics_fingerprint: Option<String>,
}

fn kinds_cover(wider: Option<&BTreeSet<SymbolKindV2>>, narrower: Option<&BTreeSet<SymbolKindV2>>) -> bool {
    match (wider, narrower) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(wider), Some(narrower)) => narrower.is_subset(wider),
    }
}

fn strictly_ascending<T: Ord>(values: &[T]) -> bool {
    values.windows(2).all(|pair| pair[0] < pair[1])
}

/// The index rows derived from one analysis, written in the same
/// transaction as its sections. Each list is replaced as a whole.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Projections {
    /// `(normalized name, kind code, scope code)` of every stored declaration.
    pub(crate) declarations: Vec<(String, i64, i64)>,
    /// `(source as written, imported name)`; an aliased import's original
    /// name, not its alias.
    pub(crate) imports: Vec<(Option<String>, String)>,
    /// Exported names (items and members only).
    pub(crate) exports: Vec<String>,
    /// `(impl self type name, member name)`.
    pub(crate) impl_members: Vec<(String, String)>,
    /// The distinct normalized names the file's occurrences use; `None` when
    /// the analysis holds no occurrences, so no use-name projection exists.
    pub(crate) used_names: Option<Vec<String>>,
}

/// One analysis to publish.
#[derive(Debug, Clone)]
pub(crate) struct WriteBundle {
    pub(crate) key: AnalysisKey,
    pub(crate) language: ProgrammingLanguage,
    pub(crate) coverage: Coverage,
    /// Every section the coverage implies, each already framed.
    pub(crate) sections: Vec<(SectionKind, Frame)>,
    pub(crate) projections: Projections,
    /// The generation the caller read and found invalid: it is replaced
    /// whatever its coverage, if it is still the stored generation.
    pub(crate) replaces_invalid: Option<i64>,
}

/// What publishing a [`WriteBundle`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WriteOutcome {
    /// The bundle is now the stored analysis, at this generation.
    Written { generation: i64 },
    /// A stored analysis already covered the bundle; nothing changed.
    KeptStored,
    /// The stored analysis and the bundle are incomparable: the caller
    /// should compute the union of the bundle and `stored` and write again.
    NeedsUnion { stored: Coverage, generation: i64 },
}

/// One analysis as read: its generation, coverage and the requested
/// sections that exist, as owned row bytes. Decoding is the caller's.
#[derive(Debug, Clone)]
pub(crate) struct ReadAnalysis {
    pub(crate) generation: i64,
    /// `Err` when the stored coverage itself cannot be decoded.
    pub(crate) coverage: Result<Coverage, String>,
    /// `(kind, wire version, frame)` for each requested section present at
    /// `generation`. A row of another generation is never returned.
    pub(crate) sections: Vec<(SectionKind, u32, Frame)>,
    /// The projections the coverage implies whose marker a lookup would not
    /// trust (missing, of another revision or generation, or disagreeing
    /// with its row count), in code order. A computed-empty projection with
    /// its marker is trusted, never listed here.
    pub(crate) untrusted_projections: Vec<Projection>,
}

/// Rebuilt projections of one stored analysis, from its verified sections.
#[derive(Debug, Clone)]
pub(crate) struct ProjectionRepair {
    pub(crate) key: AnalysisKey,
    /// The generation the sections were read at. A stored analysis of any
    /// other generation is left alone: its writer marked its own rows.
    pub(crate) generation: i64,
    pub(crate) projections: Projections,
    /// The projections to replace; the others keep their rows and markers.
    pub(crate) rebuild: Vec<Projection>,
}

/// What a [`ProjectionRepair`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RepairOutcome {
    /// The named projections now hold the rows and trusted markers.
    Repaired,
    /// The analysis was replaced or removed since it was read; nothing
    /// changed.
    Superseded,
}

/// Why the store cannot serve. Every query falls back to in-memory analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// Opening, reading or writing failed (I/O, locking past the busy
    /// timeout, write-ahead logging unavailable).
    Unavailable(String),
    /// The file is a SQLite database of another application.
    Foreign,
    /// A Tree Hugger database of an unknown layout version.
    UnknownLayout(i32),
    /// The file is not a readable SQLite database.
    Corrupt(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(reason) => write!(formatter, "database unavailable: {reason}"),
            Self::Foreign => formatter.write_str("not a Tree Hugger database (foreign application id)"),
            Self::UnknownLayout(version) => write!(formatter, "unknown Tree Hugger database layout {version}"),
            Self::Corrupt(reason) => write!(formatter, "corrupt database: {reason}"),
        }
    }
}

impl std::error::Error for StoreError {}

/// A clock in unix seconds (UTC). Every `last_used`, idle and collection
/// decision reads it.
pub(crate) type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

fn system_clock() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
}

/// How long a root or an unreferenced analysis may go unused before
/// collection removes it.
pub(crate) const IDLE_SECONDS: i64 = 30 * 86_400;
/// The least time between two successful collections.
pub(crate) const COLLECTION_INTERVAL_SECONDS: i64 = 86_400;
/// How long a claimed collection keeps others from claiming one, so a run
/// that dies between its claim and its deletions delays the next collection
/// by at most this much.
pub(crate) const COLLECTION_LEASE_SECONDS: i64 = 3_600;

/// A lossless, platform-tagged path key: tag `0` followed by the native
/// bytes on Unix, tag `1` followed by the UTF-16LE code units on Windows.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PathKey(pub(crate) Vec<u8>);

#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
#[cfg(unix)]
const NATIVE_PATH_TAG: u8 = 0;
#[cfg(windows)]
const NATIVE_PATH_TAG: u8 = 1;

#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
impl PathKey {
    #[cfg(unix)]
    pub(crate) fn from_path(path: &Path) -> PathKey {
        use std::os::unix::ffi::OsStrExt;
        let bytes = path.as_os_str().as_bytes();
        let mut key = Vec::with_capacity(bytes.len() + 1);
        key.push(NATIVE_PATH_TAG);
        key.extend_from_slice(bytes);
        PathKey(key)
    }

    #[cfg(windows)]
    pub(crate) fn from_path(path: &Path) -> PathKey {
        use std::os::windows::ffi::OsStrExt;
        let mut key = vec![NATIVE_PATH_TAG];
        for unit in path.as_os_str().encode_wide() {
            key.extend_from_slice(&unit.to_le_bytes());
        }
        PathKey(key)
    }

    /// The path, or `None` for a key written on the other platform family.
    #[cfg(unix)]
    pub(crate) fn to_path(&self) -> Option<PathBuf> {
        use std::os::unix::ffi::OsStrExt;
        let (&tag, bytes) = self.0.split_first()?;
        (tag == NATIVE_PATH_TAG).then(|| PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
    }

    /// The path, or `None` for a key written on the other platform family.
    #[cfg(windows)]
    pub(crate) fn to_path(&self) -> Option<PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        let (&tag, bytes) = self.0.split_first()?;
        if tag != NATIVE_PATH_TAG || bytes.len() % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = bytes.chunks_exact(2).map(|unit| u16::from_le_bytes([unit[0], unit[1]])).collect();
        Some(PathBuf::from(std::ffi::OsString::from_wide(&units)))
    }
}

/// A package's reconciliation generation as [`Store::begin_scope`] saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScopeGeneration(pub(crate) i64);

/// What [`Store::reconcile_scope`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
pub(crate) enum ReconcileOutcome {
    /// Another run reconciled (or collection removed) the scope since it was
    /// begun; no mapping changed.
    Skipped,
    /// The scope's mappings are now exactly the recorded files.
    Reconciled {
        generation: ScopeGeneration,
        /// Files recorded.
        files: usize,
        /// Files not recorded because their analysis is not stored.
        skipped: usize,
        /// The collection the reconciliation triggered, if one was due.
        collection: Result<Option<CollectionReport>, StoreError>,
    },
}

/// Whether a scope root exists, as collection observed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
pub(crate) enum RootState {
    Present,
    Missing,
    /// The existence check failed (for example, permission denied); the
    /// root is kept unless it is idle.
    Unknown,
}

/// The default existence check for [`Store::collect_if_due`].
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
pub(crate) fn root_state(path: &Path) -> RootState {
    match std::fs::metadata(path) {
        Ok(_) => RootState::Present,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => RootState::Missing,
        Err(_) => RootState::Unknown,
    }
}

/// What one collection removed. Sections, index rows and path mappings of
/// removed rows go with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct CollectionReport {
    pub(crate) roots_removed: usize,
    pub(crate) analyses_removed: usize,
}

/// Which names of a lookup an analysis's index holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NameMatch {
    /// The index cannot answer: its completion marker is missing, of another
    /// revision or analysis generation, or its row count disagrees, or the
    /// analysis is not stored.
    Unknown,
    /// The matched names, sorted and distinct; empty proves none is used.
    Known(Vec<String>),
}

/// What [`clear`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClearOutcome {
    /// No file exists at the path; none was created.
    Absent,
    /// Every row is gone; the file, its schema and identity remain.
    Cleared,
}

/// Delivers a job's result once its transaction has ended, or the
/// transaction's own error when ending it failed.
type Finisher = Box<dyn FnOnce(Option<StoreError>) + Send>;
type Reply<T> = mpsc::SyncSender<Result<T, StoreError>>;

fn finisher<T: Send + 'static>(reply: Reply<T>, result: Result<T, StoreError>) -> Finisher {
    Box::new(move |end_error| {
        // A caller that stopped waiting is not an error of the store.
        let _ = reply.send(match end_error {
            Some(error) => Err(error),
            None => result,
        });
    })
}

/// A handle on one opened database. Cloning shares the reader and writer.
#[derive(Debug, Clone)]
pub(crate) struct Store {
    path: PathBuf,
    inner: Arc<Inner>,
}

/// The threads of one opened store. Dropping the last handle closes both
/// queues; each thread serves what is still queued, then exits, and the
/// drop joins them.
struct Inner {
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
    clock: Clock,
    reader: Option<mpsc::Sender<reader::ReadJob>>,
    writer: Option<mpsc::Sender<writer::WriteJob>>,
    threads: Vec<JoinHandle<()>>,
}

impl fmt::Debug for Inner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Inner").field("threads", &self.threads.len()).finish_non_exhaustive()
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.reader.take();
        self.writer.take();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Inner {
    fn start(path: &Path, clock: Clock) -> Result<Inner, StoreError> {
        let writer_connection = schema::open(path)?;
        let reader_connection = schema::connect_verified(path, schema::Access::ReadWrite)?;
        let mut inner = Inner {
            clock: clock.clone(),
            reader: None,
            writer: None,
            threads: Vec::with_capacity(2),
        };
        let (reader_sender, reader_queue) = mpsc::channel();
        inner.threads.push(spawn("tree-hugger-db-reader", move || {
            reader::run(reader_connection, reader_queue);
        })?);
        inner.reader = Some(reader_sender);
        let (writer_sender, writer_queue) = mpsc::channel();
        inner.threads.push(spawn("tree-hugger-db-writer", move || {
            writer::run(writer_connection, writer_queue, clock);
        })?);
        inner.writer = Some(writer_sender);
        Ok(inner)
    }
}

fn spawn(name: &str, body: impl FnOnce() + Send + 'static) -> Result<JoinHandle<()>, StoreError> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(body)
        .map_err(|error| StoreError::Unavailable(format!("starting the {name} thread: {error}")))
}

type Registry = Mutex<HashMap<PathBuf, Weak<Inner>>>;

fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(Registry::default)
}

/// The registry key of `path`: its canonical parent joined with its file
/// name, so spellings of one location share a store whether or not the file
/// exists yet.
fn registry_key(path: &Path) -> PathBuf {
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => {
            let parent = if parent.as_os_str().is_empty() { Path::new(".") } else { parent };
            parent.canonicalize().map_or_else(|_| path.to_path_buf(), |parent| parent.join(name))
        }
        _ => path.to_path_buf(),
    }
}

fn disconnected() -> StoreError {
    StoreError::Unavailable("the database thread stopped".to_owned())
}

impl Store {
    /// Opens (creating when absent or zero-length) the database at `path`.
    pub(crate) fn open(path: &Path) -> Result<Self, StoreError> {
        let key = registry_key(path);
        // Held across the open so two threads opening one path cannot start
        // two writers.
        let mut stores = registry().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        stores.retain(|_, inner| inner.strong_count() > 0);
        if let Some(inner) = stores.get(&key).and_then(Weak::upgrade) {
            return Ok(Store {
                path: path.to_path_buf(),
                inner,
            });
        }
        let inner = Arc::new(Inner::start(path, Arc::new(system_clock))?);
        stores.insert(key, Arc::downgrade(&inner));
        Ok(Store {
            path: path.to_path_buf(),
            inner,
        })
    }

    /// Opens a store that shares nothing with other handles on `path`, as a
    /// second process would, reading time from `clock`. Never registered.
    #[cfg(test)]
    pub(crate) fn open_with_clock(path: &Path, clock: Clock) -> Result<Self, StoreError> {
        Ok(Store {
            path: path.to_path_buf(),
            inner: Arc::new(Inner::start(path, clock)?),
        })
    }

    /// [`Store::open_with_clock`] with the system clock.
    #[cfg(test)]
    pub(crate) fn open_unshared(path: &Path) -> Result<Self, StoreError> {
        Self::open_with_clock(path, Arc::new(system_clock))
    }

#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(test)]
    pub(crate) fn shares_with(&self, other: &Store) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
    fn now(&self) -> i64 {
        (self.inner.clock)()
    }

    fn ask_reader<T>(&self, job: impl FnOnce(Reply<T>) -> reader::ReadJob) -> Result<T, StoreError> {
        let (reply, answer) = mpsc::sync_channel(1);
        self.inner.reader.as_ref().ok_or_else(disconnected)?.send(job(reply)).map_err(|_| disconnected())?;
        answer.recv().map_err(|_| disconnected())?
    }

    fn ask_writer<T>(&self, job: impl FnOnce(Reply<T>) -> writer::WriteJob) -> Result<T, StoreError> {
        let (reply, answer) = mpsc::sync_channel(1);
        self.inner.writer.as_ref().ok_or_else(disconnected)?.send(job(reply)).map_err(|_| disconnected())?;
        answer.recv().map_err(|_| disconnected())?
    }

    /// Reads `sections` of `key`; `Ok(None)` when no analysis is stored.
    pub(crate) fn read(&self, key: AnalysisKey, sections: &[SectionKind]) -> Result<Option<ReadAnalysis>, StoreError> {
        let sections = sections.to_vec();
        self.ask_reader(|reply| reader::ReadJob::Read { key, sections, reply })
    }

    /// Publishes `bundle` through the writer and waits for its outcome.
    pub(crate) fn write(&self, bundle: WriteBundle) -> Result<WriteOutcome, StoreError> {
        self.ask_writer(|reply| writer::WriteJob::Publish(Box::new(bundle), reply))
    }

    /// Replaces the projections `repair` names, rows and markers in one
    /// write, if the analysis is still at the generation it was read at.
    pub(crate) fn repair_projections(&self, repair: ProjectionRepair) -> Result<RepairOutcome, StoreError> {
        self.ask_writer(|reply| writer::WriteJob::RepairProjections(Box::new(repair), reply))
    }

    /// Marks the stored analyses among `keys` as used now.
    pub(crate) fn touch(&self, keys: &[AnalysisKey]) -> Result<(), StoreError> {
        if keys.is_empty() {
            return Ok(());
        }
        let keys = keys.to_vec();
        self.ask_writer(|reply| writer::WriteJob::Touch(keys, reply))
    }

    /// Records `root` as used now and returns its generation, which a later
    /// [`Store::reconcile_scope`] of the same inventory must present.
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
    pub(crate) fn begin_scope(&self, root: &Path) -> Result<ScopeGeneration, StoreError> {
        let root = PathKey::from_path(root);
        self.ask_writer(|reply| writer::WriteJob::BeginScope(root, reply))
    }

    /// Replaces `root`'s path mappings with `files`, a complete inventory
    /// taken after [`Store::begin_scope`] returned `seen`, then runs a due
    /// collection with [`root_state`].
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
    pub(crate) fn reconcile_scope(
        &self,
        root: &Path,
        seen: ScopeGeneration,
        files: Vec<(PathBuf, AnalysisKey)>,
    ) -> Result<ReconcileOutcome, StoreError> {
        let root = PathKey::from_path(root);
        let files = files
            .into_iter()
            .map(|(path, key)| (PathKey::from_path(&path), key))
            .collect();
        let reconciled = self.ask_writer(|reply| writer::WriteJob::Reconcile {
            root,
            seen,
            files,
            reply,
        })?;
        Ok(match reconciled {
            None => ReconcileOutcome::Skipped,
            Some(writer::Reconciled {
                generation,
                files,
                skipped,
            }) => ReconcileOutcome::Reconciled {
                generation,
                files,
                skipped,
                collection: self.collect_if_due(&root_state),
            },
        })
    }

    /// Collects when no collection succeeded in the last day and none is
    /// claimed: removes roots `root_state` reports missing and roots idle for
    /// [`IDLE_SECONDS`], unless they changed since they were listed, then
    /// every analysis no path maps to and idle for as long. `Ok(None)` when
    /// no collection was due. Roots are checked outside any transaction.
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
    pub(crate) fn collect_if_due(
        &self,
        root_state: &dyn Fn(&Path) -> RootState,
    ) -> Result<Option<CollectionReport>, StoreError> {
        let Some(roots) = self.ask_writer(writer::WriteJob::ClaimCollection)? else {
            return Ok(None);
        };
        let idle_before = self.now().saturating_sub(IDLE_SECONDS);
        let doomed: Vec<writer::ListedRoot> = roots
            .into_iter()
            .filter(|root| {
                root.last_used <= idle_before
                    || root.root.to_path().is_some_and(|path| root_state(&path) == RootState::Missing)
            })
            .collect();
        self.ask_writer(|reply| writer::WriteJob::Collect { doomed, reply }).map(Some)
    }

    /// Which of `names` each of `keys` uses or imports, from the use-name
    /// and import-name indexes (imported names, not aliases) read in one
    /// snapshot, in the order of `keys`: the union of both indexes' matches,
    /// or [`NameMatch::Unknown`] unless both indexes are trusted.
    pub(crate) fn lookup_reference_names(
        &self,
        keys: &[AnalysisKey],
        names: &[String],
    ) -> Result<Vec<(AnalysisKey, NameMatch)>, StoreError> {
        self.lookup(reader::LookupProjections::References, keys, names)
    }

    /// Which of `names` the use-name index of each of `keys` holds, in the
    /// order of `keys`.
#[cfg_attr(not(test), allow(dead_code, reason = "the single-index lookups serve the store's own tests"))]
    pub(crate) fn lookup_used_names(
        &self,
        keys: &[AnalysisKey],
        names: &[String],
    ) -> Result<Vec<(AnalysisKey, NameMatch)>, StoreError> {
        self.lookup(reader::LookupProjections::One(schema::Projection::Used), keys, names)
    }

    /// Which of `names` the import index (imported names, not aliases) of
    /// each of `keys` holds, in the order of `keys`.
#[cfg_attr(not(test), allow(dead_code, reason = "the single-index lookups serve the store's own tests"))]
    pub(crate) fn lookup_imported_names(
        &self,
        keys: &[AnalysisKey],
        names: &[String],
    ) -> Result<Vec<(AnalysisKey, NameMatch)>, StoreError> {
        self.lookup(reader::LookupProjections::One(schema::Projection::Import), keys, names)
    }

    /// Which of `names` the declaration index of each of `keys` holds, in
    /// the order of `keys`.
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
    pub(crate) fn lookup_declared_names(
        &self,
        keys: &[AnalysisKey],
        names: &[String],
    ) -> Result<Vec<(AnalysisKey, NameMatch)>, StoreError> {
        self.lookup(reader::LookupProjections::One(schema::Projection::Declared), keys, names)
    }

    /// Sends one reader job for the distinct `keys` and answers in the order
    /// of `keys`, repeating the answer of a key listed more than once.
    fn lookup(
        &self,
        projections: reader::LookupProjections,
        keys: &[AnalysisKey],
        names: &[String],
    ) -> Result<Vec<(AnalysisKey, NameMatch)>, StoreError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut seen = HashSet::with_capacity(keys.len());
        let distinct: Vec<AnalysisKey> = keys.iter().copied().filter(|key| seen.insert(*key)).collect();
        let mut names = names.to_vec();
        names.sort_unstable();
        names.dedup();
        let answers: HashMap<AnalysisKey, NameMatch> = self
            .ask_reader(|reply| reader::ReadJob::Lookup {
                projections,
                keys: distinct,
                names,
                reply,
            })?
            .into_iter()
            .collect();
        Ok(keys
            .iter()
            .map(|key| (*key, answers.get(key).cloned().unwrap_or(NameMatch::Unknown)))
            .collect())
    }

    /// Every stored analysis key, sorted.
#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
    pub(crate) fn keys(&self) -> Result<Vec<AnalysisKey>, StoreError> {
        self.ask_reader(reader::ReadJob::Keys)
    }
}

/// Reads `sections` of `key` from the database at `path` without creating,
/// converting or changing anything: `Ok(None)` when the file or the analysis
/// is absent.
pub(crate) fn probe(path: &Path, key: AnalysisKey, sections: &[SectionKind]) -> Result<Option<ReadAnalysis>, StoreError> {
    if !schema::holds_database(path)? {
        return Ok(None);
    }
    let mut connection = schema::connect_verified(path, schema::Access::ReadOnly)?;
    let transaction = connection.transaction().map_err(schema::classify)?;
    let analysis = reader::read_analysis(&transaction, key, sections).map_err(schema::classify)?;
    transaction.commit().map_err(schema::classify)?;
    Ok(analysis)
}

/// Deletes every row of the recognized database at `path` in one write
/// transaction, keeping the file, schema and identity. An absent path stays
/// absent; a zero-length file holds no rows and is left as it is.
pub(crate) fn clear(path: &Path) -> Result<ClearOutcome, StoreError> {
    match std::fs::metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(ClearOutcome::Absent),
        Err(error) => return Err(StoreError::Unavailable(error.to_string())),
        Ok(metadata) if metadata.len() == 0 => return Ok(ClearOutcome::Cleared),
        Ok(_) => {}
    }
    let mut connection = schema::connect_verified(path, schema::Access::ReadWrite)?;
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(schema::classify)?;
    transaction.execute_batch(schema::CLEAR).map_err(schema::classify)?;
    transaction.commit().map_err(schema::classify)?;
    Ok(ClearOutcome::Cleared)
}

/// A plain read-write connection (foreign keys on) for tests that inspect or
/// damage rows behind the store's back (`cache::testing`).
pub(crate) fn with_test_connection<T>(
    path: &Path,
    f: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    let connection = rusqlite::Connection::open(path)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    f(&connection)
}

#[cfg(test)]
mod tests;
