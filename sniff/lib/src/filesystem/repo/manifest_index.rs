//! Manifest indexing and package discovery from filesystem walks.
//!
//! Provides:
//! - [`CargoLockVersions`] — resolved versions extracted from `Cargo.lock`.
//! - [`ManifestIndex`] — fast index of manifest-bearing directories under a tree.
//! - Package discovery helpers that build [`Package`] values from manifest paths.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use biscuit_file::toml_crate;
use serde::de::{self, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::performance;
use crate::performance::counters;

use super::detection::normalize_path;
use super::glob::PACKAGE_MANIFEST_FILE_NAMES;
use super::seed::PackageSeed;
use super::standard::{MonorepoStandard, PackageProvenance};

/// Resolved versions from Cargo.lock.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct CargoLockVersions {
    versions: HashMap<String, Vec<String>>,
}

impl CargoLockVersions {
    /// Build the version index from a typed `Cargo.lock` document.
    ///
    /// Only `package[].name` and `package[].version` are retained, with every
    /// version of a name kept in lockfile order. Entries that are not tables,
    /// or whose `name` or `version` is absent or not a string, are skipped; a
    /// missing or non-array `package` yields an empty index.
    pub(crate) fn from_document(document: &CargoLockDocument) -> Self {
        let mut versions: HashMap<String, Vec<String>> = HashMap::new();
        for entry in &document.package.entries {
            if let (Some(name), Some(version)) = (entry.name.lenient(), entry.version.lenient()) {
                versions
                    .entry(name.clone())
                    .or_default()
                    .push(version.clone());
            }
        }
        Self { versions }
    }

    /// Parse `Cargo.lock` content into a version index.
    ///
    /// ## Returns
    ///
    /// `None` only when `content` is not valid TOML.
    #[cfg(test)]
    fn from_lock_str(content: &str) -> Option<Self> {
        let lock: CargoLockDocument = toml_crate::from_str(content).ok()?;
        Some(Self::from_document(&lock))
    }

    /// The generic `toml::Value` parser that [`Self::from_lock_str`] replaced,
    /// kept as the parity oracle.
    #[cfg(test)]
    pub(crate) fn parse_reference(content: &str) -> Option<Self> {
        let parsed: toml_crate::Value = toml_crate::from_str(content).ok()?;

        let mut versions: HashMap<String, Vec<String>> = HashMap::new();

        if let Some(packages) = parsed.get("package").and_then(|p| p.as_array()) {
            for pkg in packages {
                if let (Some(name), Some(version)) = (
                    pkg.get("name").and_then(|n| n.as_str()),
                    pkg.get("version").and_then(|v| v.as_str()),
                ) {
                    versions
                        .entry(name.to_string())
                        .or_default()
                        .push(version.to_string());
                }
            }
        }

        Some(Self { versions })
    }

    /// Resolve the version for a dependency name.
    ///
    /// Returns the first resolved version if available.
    pub fn resolve(&self, name: &str) -> Option<String> {
        self.versions.get(name).and_then(|v| v.first()).cloned()
    }
}

/// The part of a `Cargo.lock` document that [`CargoLockVersions`], lockfile
/// corroboration, and the strict dependency projection
/// (`parse_cargo_lock_dependencies`) retain.
///
/// Every other key (each entry's `checksum`, and the contents of `metadata`)
/// is skipped through `IgnoredAny` rather than allocated. Each level is
/// lenient, matching the generic parser this replaced: a value of the wrong
/// shape is recorded as [`LockField::WrongType`] (or in [`LockedPackages`])
/// instead of failing the parse, so the version index can skip it while the
/// strict views reject it.
#[derive(Deserialize)]
pub(crate) struct CargoLockDocument {
    #[serde(default, deserialize_with = "lock_version")]
    pub(crate) version: LockVersion,
    /// Present only in v1 lockfiles, which kept checksums there.
    #[serde(default)]
    pub(crate) metadata: Option<IgnoredAny>,
    #[serde(default)]
    pub(crate) package: LockedPackages,
}

/// The top-level `version` key of a `Cargo.lock`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockVersion {
    /// v1 and v2 lockfiles have no `version` key.
    #[default]
    Absent,
    Integer(i64),
    /// Present but not an integer.
    Other,
}

/// The `package` array.
#[derive(Default)]
pub(crate) struct LockedPackages {
    pub(crate) entries: Vec<LockedPackage>,
    /// Whether `package` was an array. A missing key or a value of another
    /// shape is an empty, non-array index.
    pub(crate) is_array: bool,
    /// Array elements dropped because they were not tables.
    pub(crate) skipped: usize,
    /// For each dropped element: its array position, the TOML kind found,
    /// and its byte range when the parser reports one.
    pub(crate) skipped_at: Vec<(usize, &'static str, Option<std::ops::Range<usize>>)>,
    /// The TOML kind `package` held when it was present but not an array.
    pub(crate) wrong_type: Option<&'static str>,
}

#[derive(Deserialize)]
pub(crate) struct LockedPackage {
    #[serde(default)]
    pub(crate) name: LockField<String>,
    #[serde(default)]
    pub(crate) version: LockField<String>,
    /// A workspace member never names one.
    #[serde(default)]
    pub(crate) source: LockField<String>,
    #[serde(default)]
    pub(crate) dependencies: LockField<Vec<LockField<String>>>,
    /// Position in the `package` array, counting non-table elements.
    #[serde(skip)]
    pub(crate) index: usize,
    /// Byte range of the entry in the document, when the parser reports one.
    #[serde(skip)]
    pub(crate) span: Option<std::ops::Range<usize>>,
}

/// One value of a lockfile key, keeping a wrong shape apart from absence so
/// the strict views can reject it while the lenient ones skip it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum LockField<T> {
    #[default]
    Absent,
    Present(T),
    /// The TOML kind found instead (`integer`, `table`, …).
    WrongType(&'static str),
}

impl<T> LockField<T> {
    /// The value, with a wrong shape read as absent (the lenient views).
    pub(crate) fn lenient(&self) -> Option<&T> {
        match self {
            LockField::Present(value) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn is_absent(&self) -> bool {
        matches!(self, LockField::Absent)
    }
}

/// Visits any TOML value, producing `on_str`/`on_seq` for the accepted kind
/// and [`LockField::WrongType`] for the rest.
macro_rules! wrong_kind_visits {
    ($value:ty) => {
        fn visit_bool<E: de::Error>(self, _: bool) -> Result<$value, E> {
            Ok(LockField::WrongType("boolean"))
        }

        fn visit_i64<E: de::Error>(self, _: i64) -> Result<$value, E> {
            Ok(LockField::WrongType("integer"))
        }

        fn visit_u64<E: de::Error>(self, _: u64) -> Result<$value, E> {
            Ok(LockField::WrongType("integer"))
        }

        fn visit_f64<E: de::Error>(self, _: f64) -> Result<$value, E> {
            Ok(LockField::WrongType("float"))
        }

        // Also reached by TOML datetimes, which serde sees as a map.
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<$value, A::Error> {
            IgnoredAny.visit_map(map)?;
            Ok(LockField::WrongType("table"))
        }
    };
}

impl<'de> Deserialize<'de> for LockField<String> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StringField;

        impl<'de> Visitor<'de> for StringField {
            type Value = LockField<String>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("any TOML value")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(LockField::Present(value.to_owned()))
            }

            fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
                Ok(LockField::Present(value))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                IgnoredAny.visit_seq(seq)?;
                Ok(LockField::WrongType("array"))
            }

            wrong_kind_visits!(LockField<String>);
        }

        deserializer.deserialize_any(StringField)
    }
}

impl<'de> Deserialize<'de> for LockField<Vec<LockField<String>>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StringList;

        impl<'de> Visitor<'de> for StringList {
            type Value = LockField<Vec<LockField<String>>>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("any TOML value")
            }

            fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(LockField::WrongType("string"))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<LockField<String>>()? {
                    items.push(item);
                }
                Ok(LockField::Present(items))
            }

            wrong_kind_visits!(LockField<Vec<LockField<String>>>);
        }

        deserializer.deserialize_any(StringList)
    }
}

/// One `package` array element: the entry, or the TOML kind found instead
/// of a table.
struct LockedPackageEntry(Result<LockedPackage, &'static str>);

fn lock_version<'de, D: Deserializer<'de>>(deserializer: D) -> Result<LockVersion, D::Error> {
    struct LockVersionVisitor;

    impl<'de> Visitor<'de> for LockVersionVisitor {
        type Value = LockVersion;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("any TOML value")
        }

        fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
            Ok(LockVersion::Integer(value))
        }

        fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
            Ok(i64::try_from(value).map_or(LockVersion::Other, LockVersion::Integer))
        }

        fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
            Ok(LockVersion::Other)
        }

        fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
            Ok(LockVersion::Other)
        }

        fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
            Ok(LockVersion::Other)
        }

        fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
            IgnoredAny.visit_seq(seq)?;
            Ok(LockVersion::Other)
        }

        // Also reached by TOML datetimes, which serde sees as a map.
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            IgnoredAny.visit_map(map)?;
            Ok(LockVersion::Other)
        }
    }

    deserializer.deserialize_any(LockVersionVisitor)
}

impl<'de> Deserialize<'de> for LockedPackageEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EntryVisitor;

        impl<'de> Visitor<'de> for EntryVisitor {
            type Value = LockedPackageEntry;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("any TOML value")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                LockedPackage::deserialize(de::value::MapAccessDeserializer::new(map))
                    .map(|package| LockedPackageEntry(Ok(package)))
            }

            fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(LockedPackageEntry(Err("string")))
            }

            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(LockedPackageEntry(Err("boolean")))
            }

            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(LockedPackageEntry(Err("integer")))
            }

            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(LockedPackageEntry(Err("integer")))
            }

            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(LockedPackageEntry(Err("float")))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                IgnoredAny.visit_seq(seq)?;
                Ok(LockedPackageEntry(Err("array")))
            }
        }

        deserializer.deserialize_any(EntryVisitor)
    }
}

impl<'de> Deserialize<'de> for LockedPackages {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PackagesVisitor;

        fn wrong(kind: &'static str) -> LockedPackages {
            LockedPackages {
                wrong_type: Some(kind),
                ..LockedPackages::default()
            }
        }

        impl<'de> Visitor<'de> for PackagesVisitor {
            type Value = LockedPackages;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("any TOML value")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut packages = LockedPackages {
                    entries: Vec::with_capacity(seq.size_hint().unwrap_or(0)),
                    is_array: true,
                    ..LockedPackages::default()
                };
                let mut index = 0;
                // `Spanned` locates each entry for the strict view's errors.
                while let Some(spanned) = seq.next_element::<toml_crate::Spanned<LockedPackageEntry>>()? {
                    let span = Some(spanned.span());
                    match spanned.into_inner().0 {
                        Ok(mut entry) => {
                            entry.index = index;
                            entry.span = span;
                            packages.entries.push(entry);
                        }
                        Err(kind) => {
                            packages.skipped += 1;
                            packages.skipped_at.push((index, kind, span));
                        }
                    }
                    index += 1;
                }
                Ok(packages)
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                IgnoredAny.visit_map(map)?;
                Ok(wrong("table"))
            }

            fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(wrong("string"))
            }

            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(wrong("boolean"))
            }

            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(wrong("integer"))
            }

            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(wrong("integer"))
            }

            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(wrong("float"))
            }
        }

        deserializer.deserialize_any(PackagesVisitor)
    }
}

/// Manifest file type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ManifestKind {
    Cargo,
    Node,
    Python,
    Go,
}

/// Manifest entry storing both the original path and its canonicalized form.
///
/// Pre-normalizing at index-build time eliminates per-query `canonicalize`
/// syscalls during `package_dirs_in_tree` lookups.
#[derive(Debug, Clone)]
pub(crate) struct ManifestEntry {
    /// Original parent directory path (as discovered).
    pub(crate) original: PathBuf,
    /// Canonicalized parent directory path (resolved at build time).
    pub(crate) canonical: PathBuf,
    /// Kinds of manifests detected in this directory.
    #[allow(dead_code)]
    pub(crate) kinds: HashSet<ManifestKind>,
}

/// Index of all manifest files in a directory tree.
///
/// Performs a single directory walk and caches manifest locations,
/// avoiding redundant filesystem traversals during package discovery.
/// Each entry is canonicalized once at build time so that downstream
/// [`ManifestIndex::package_dirs_in_tree`] queries do not perform any syscalls.
///
/// ## Notes
///
/// `entries` is sorted by `canonical` at construction, which is what lets a
/// subtree query resolve as a binary-searched contiguous range instead of a scan
/// over every manifest in the repository. On a 375-package workspace the scan
/// form is O(packages²).
#[derive(Debug, Clone)]
pub(crate) struct ManifestIndex {
    /// Sorted by `canonical`. Invariant relied on by `subtree_range`.
    pub(crate) entries: Vec<ManifestEntry>,
}

impl ManifestIndex {
    /// Build manifest index by walking the directory tree once.
    pub(crate) fn build(root: &Path) -> Self {
        use crate::filesystem::file_types::should_skip_directory_name;
        use ignore::{WalkBuilder, WalkState};
        use std::sync::{Arc, Mutex};

        /// Per-worker state for one `build_parallel` thread.
        ///
        /// The collector is what makes this worker's reads visible: recording
        /// writes to a thread-local buffer that only a `WorkerCollector`'s drop
        /// drains, so without one every `is_generated_manifest` read this
        /// worker performs would be silently discarded from the report.
        struct ManifestWorker {
            shared: Arc<Mutex<Vec<(PathBuf, ManifestKind)>>>,
            collector: performance::WorkerCollector,
            local: Vec<(PathBuf, ManifestKind)>,
        }

        impl Drop for ManifestWorker {
            fn drop(&mut self) {
                if self.local.is_empty() {
                    return;
                }
                let mut shared = self
                    .shared
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                shared.append(&mut self.local);
            }
        }

        let shared: Arc<Mutex<Vec<(PathBuf, ManifestKind)>>> = Arc::new(Mutex::new(Vec::new()));

        performance::increment_counter(counters::FS_READ_DIRS, 1);
        WalkBuilder::new(root)
            .hidden(false)
            .git_ignore(true)
            .git_global(true)
            .git_exclude(true)
            .filter_entry(|entry| {
                if !entry.file_type().is_some_and(|ft| ft.is_dir()) {
                    return true;
                }
                !entry
                    .file_name()
                    .to_str()
                    .is_some_and(should_skip_directory_name)
            })
            .build_parallel()
            .run(|| {
                let mut worker = ManifestWorker {
                    shared: Arc::clone(&shared),
                    collector: performance::WorkerCollector::inherit(),
                    local: Vec::new(),
                };
                Box::new(move |result| {
                    // The first callback is the earliest point that runs on
                    // this worker's own thread, which is where the collector
                    // must live.
                    worker.collector.activate();
                    let Ok(entry) = result else {
                        return WalkState::Continue;
                    };
                    if !entry.file_type().is_some_and(|ft| ft.is_file()) {
                        return WalkState::Continue;
                    }

                    let file_name = entry.file_name().to_string_lossy();
                    let kind = match file_name.as_ref() {
                        "Cargo.toml" => ManifestKind::Cargo,
                        "package.json" => ManifestKind::Node,
                        "pyproject.toml" => ManifestKind::Python,
                        "go.mod" => ManifestKind::Go,
                        _ => return WalkState::Continue,
                    };

                    if is_generated_manifest(entry.path()) {
                        return WalkState::Continue;
                    }
                    if is_fixture_manifest(entry.path()) {
                        return WalkState::Continue;
                    }

                    let Some(parent) = entry.path().parent() else {
                        return WalkState::Continue;
                    };

                    worker.local.push((parent.to_path_buf(), kind));
                    WalkState::Continue
                })
            });

        let mut accumulated = shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut grouped: HashMap<PathBuf, HashSet<ManifestKind>> = HashMap::new();
        for (path, kind) in accumulated.drain(..) {
            grouped.entry(path).or_default().insert(kind);
        }
        Self::from_grouped(grouped)
    }

    pub(crate) fn from_manifest_paths(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut grouped: HashMap<PathBuf, HashSet<ManifestKind>> = HashMap::new();

        for path in paths {
            let Some(file_name) = path.file_name().and_then(|value| value.to_str()) else {
                continue;
            };

            let kind = match file_name {
                "Cargo.toml" => ManifestKind::Cargo,
                "package.json" => ManifestKind::Node,
                "pyproject.toml" => ManifestKind::Python,
                "go.mod" => ManifestKind::Go,
                _ => continue,
            };

            let Some(parent) = path.parent() else {
                continue;
            };

            grouped
                .entry(parent.to_path_buf())
                .or_default()
                .insert(kind);
        }

        Self::from_grouped(grouped)
    }

    fn from_grouped(grouped: HashMap<PathBuf, HashSet<ManifestKind>>) -> Self {
        let mut entries: Vec<ManifestEntry> = grouped
            .into_iter()
            .map(|(original, kinds)| {
                let canonical = normalize_path(&original);
                ManifestEntry {
                    original,
                    canonical,
                    kinds,
                }
            })
            .collect();
        entries.sort_by(|a, b| a.canonical.cmp(&b.canonical));
        Self { entries }
    }

    /// The contiguous entry range whose canonical paths lie under `search_root`.
    ///
    /// ## Notes
    ///
    /// Sound because `entries` is sorted by `canonical` and `Path`'s ordering is
    /// componentwise: every descendant of `search_root` sorts at or after it, and
    /// the first non-descendant ends the run. The membership test stays
    /// `Path::starts_with` (componentwise), so a sibling sharing a textual prefix
    /// — `crates/pkg-a2` against `crates/pkg-a` — is excluded rather than
    /// silently claimed, which a string-prefix range would get wrong.
    fn subtree_range(&self, search_root: &Path) -> &[ManifestEntry] {
        let start = self
            .entries
            .partition_point(|entry| entry.canonical.as_path() < search_root);
        let tail = &self.entries[start..];
        let len = tail.partition_point(|entry| entry.canonical.starts_with(search_root));
        &tail[..len]
    }

    /// Get directories containing manifests within a specific subtree.
    ///
    /// Uses the pre-canonicalized entries built at index construction time, so
    /// no filesystem syscalls occur during the query. The `search_root` and
    /// `root` parameters are lexically normalized (not canonicalized) so the
    /// comparison is syscall-free.
    pub(crate) fn package_dirs_in_tree(&self, search_root: &Path, root: &Path) -> Vec<&Path> {
        let search_root_normalized = normalize_path(search_root);
        let root_normalized = normalize_path(root);

        self.subtree_range(&search_root_normalized)
            .iter()
            .filter(|entry| entry.canonical != root_normalized)
            .map(|entry| entry.original.as_path())
            .collect()
    }

    /// The manifest kinds observed at `dir`, empty when nothing was observed.
    ///
    /// Presence is proof; absence is not. The index omits generated and fixture
    /// manifests by design, so an empty set never means "no manifest exists".
    pub(crate) fn kinds_at(&self, dir: &Path) -> HashSet<ManifestKind> {
        let normalized = normalize_path(dir);
        self.entries
            .binary_search_by(|entry| entry.canonical.cmp(&normalized))
            .map(|index| self.entries[index].kinds.clone())
            .unwrap_or_default()
    }
}

pub(crate) fn is_generated_manifest(path: &Path) -> bool {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };

    if !matches!(file_name, "Cargo.toml" | "pyproject.toml") {
        return false;
    }

    performance::increment_counter(counters::FS_FILE_OPENS, 1);
    let Ok(content) = std::fs::read_to_string(path) else {
        return false;
    };
    performance::increment_counter(counters::FS_BYTES_READ, content.len() as u64);
    let content_lower = content.to_lowercase();

    content_lower.contains("automatically generated")
        || content_lower.contains("auto-generated")
        || content_lower.contains("do not edit manually")
}

pub(crate) fn is_fixture_manifest(path: &Path) -> bool {
    let components: Vec<String> = path
        .components()
        .filter_map(|component| component.as_os_str().to_str().map(|s| s.to_lowercase()))
        .collect();

    if components
        .iter()
        .any(|component| matches!(component.as_str(), "__fixtures__" | "testdata"))
    {
        return true;
    }

    components.windows(2).any(|window| {
        matches!(window[0].as_str(), "test" | "tests" | "spec" | "specs") && window[1] == "fixtures"
    })
}

/// Discover boundaries using the manifest index if available, otherwise walk.
pub(super) fn discover_seeds_with_optional_index(
    root: &Path,
    standard: MonorepoStandard,
    provenance: PackageProvenance,
    index: Option<&ManifestIndex>,
) -> Vec<PackageSeed> {
    match index {
        // `package_dirs_in_tree` excludes the root itself, matching
        // `discover_seeds_from_manifests_in_tree`'s `parent == search_root` skip.
        Some(idx) => idx
            .package_dirs_in_tree(root, root)
            .iter()
            .map(|path| seed_from_index(path, root, standard, provenance, idx))
            .collect(),
        None => discover_seeds_from_manifests_in_tree(root, root, standard, provenance),
    }
}

/// A seed carrying the manifest kinds the index observed at `path`.
pub(super) fn seed_from_index(
    path: &Path,
    root: &Path,
    standard: MonorepoStandard,
    provenance: PackageProvenance,
    index: &ManifestIndex,
) -> PackageSeed {
    let mut seed = PackageSeed::new(path, root, standard, provenance);
    seed.evidence = index.kinds_at(path).into_iter().collect();
    seed
}

pub(super) fn discover_seeds_from_manifests_in_tree(
    search_root: &Path,
    repo_root: &Path,
    standard: MonorepoStandard,
    provenance: PackageProvenance,
) -> Vec<PackageSeed> {
    let mut discovered_dirs = HashSet::new();

    performance::increment_counter(counters::FS_READ_DIRS, 1);
    let walker = walkdir::WalkDir::new(search_root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            if !entry.file_type().is_dir() {
                return true;
            }

            let name = entry.file_name().to_string_lossy();
            name != ".git"
                && name != "node_modules"
                && name != "target"
                && name != ".turbo"
                && name != "dist"
                && name != "build"
        });

    for entry in walker.filter_map(|entry| entry.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }

        let file_name = entry.file_name().to_string_lossy();
        let is_manifest = PACKAGE_MANIFEST_FILE_NAMES.contains(&file_name.as_ref());
        if !is_manifest {
            continue;
        }
        if is_generated_manifest(entry.path()) {
            continue;
        }
        if is_fixture_manifest(entry.path()) {
            continue;
        }

        let Some(parent) = entry.path().parent() else {
            continue;
        };
        if parent == search_root {
            continue;
        }
        discovered_dirs.insert(parent.to_path_buf());
    }

    let mut dirs: Vec<PathBuf> = discovered_dirs.into_iter().collect();
    dirs.sort();

    dirs.iter()
        .map(|path| PackageSeed::new(path, repo_root, standard, provenance))
        .collect()
}

/// Discover boundaries from the manifest index (optimized path).
///
/// Uses the pre-built manifest index instead of walking the filesystem.
pub(crate) fn discover_seeds_from_index(
    search_root: &Path,
    repo_root: &Path,
    standard: MonorepoStandard,
    provenance: PackageProvenance,
    index: &ManifestIndex,
) -> Vec<PackageSeed> {
    index
        .package_dirs_in_tree(search_root, repo_root)
        .iter()
        .map(|path| seed_from_index(path, repo_root, standard, provenance, index))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // ============================================================================
    // ManifestIndex normalization tests (Phase 3)
    // ============================================================================

    /// The name-to-kind matches cannot name the shared list directly, so this
    /// keeps them from drifting away from it.
    #[test]
    fn manifest_index_recognizes_every_package_manifest_file_name() {
        for name in PACKAGE_MANIFEST_FILE_NAMES {
            let dir = PathBuf::from("/repo/pkg");
            let index = ManifestIndex::from_manifest_paths(vec![dir.join(name)]);

            assert_eq!(index.kinds_at(&dir).len(), 1, "{name} not recognized");
        }
    }

    #[test]
    fn manifest_index_package_dirs_in_tree_uses_normalized_paths() {
        let index = ManifestIndex::from_manifest_paths(vec![
            PathBuf::from("/repo/crates/pkg-a/Cargo.toml"),
            PathBuf::from("/repo/crates/pkg-b/Cargo.toml"),
            PathBuf::from("/repo/apps/app-a/package.json"),
            PathBuf::from("/repo/vendor/some-lib/Cargo.toml"),
        ]);

        let search_root = Path::new("/repo/crates/../crates");
        let root = Path::new("/repo");
        let dirs = index.package_dirs_in_tree(search_root, root);

        assert_eq!(dirs.len(), 2);
        assert!(dirs.contains(&Path::new("/repo/crates/pkg-a")));
        assert!(dirs.contains(&Path::new("/repo/crates/pkg-b")));
    }

    #[test]
    fn manifest_index_package_dirs_excludes_root() {
        let index = ManifestIndex::from_manifest_paths(vec![
            PathBuf::from("/repo/Cargo.toml"),
            PathBuf::from("/repo/crates/pkg-a/Cargo.toml"),
        ]);

        let dirs = index.package_dirs_in_tree(Path::new("/repo"), Path::new("/repo"));

        assert_eq!(dirs.len(), 1);
        assert!(dirs.contains(&Path::new("/repo/crates/pkg-a")));
    }

    #[test]
    fn manifest_index_package_dirs_returns_empty_for_no_match() {
        let index = ManifestIndex::from_manifest_paths(vec![PathBuf::from(
            "/repo/crates/pkg-a/Cargo.toml",
        )]);

        let dirs = index.package_dirs_in_tree(Path::new("/other"), Path::new("/repo"));
        assert!(dirs.is_empty());
    }

    #[test]
    fn manifest_index_preserves_original_paths_in_output() {
        let index = ManifestIndex::from_manifest_paths(vec![PathBuf::from(
            "/repo/crates/pkg-a/Cargo.toml",
        )]);

        let dirs = index.package_dirs_in_tree(Path::new("/repo"), Path::new("/repo"));
        assert_eq!(dirs.len(), 1);
        assert_eq!(dirs[0], Path::new("/repo/crates/pkg-a"));
    }

    #[test]
    fn manifest_index_build_deduplicates_same_dir_different_manifests() {
        let index = ManifestIndex::from_manifest_paths(vec![
            PathBuf::from("/repo/crates/pkg-a/Cargo.toml"),
            PathBuf::from("/repo/crates/pkg-a/package.json"),
        ]);

        assert_eq!(index.entries.len(), 1);
        let entry = &index.entries[0];
        assert_eq!(entry.original, PathBuf::from("/repo/crates/pkg-a"));
        assert!(entry.kinds.contains(&ManifestKind::Cargo));
        assert!(entry.kinds.contains(&ManifestKind::Node));
    }

    // ============================================================================
    // CargoLockVersions tests
    // ============================================================================

    #[test]
    fn cargo_lock_versions_resolve_finds_first_match() {
        let versions = CargoLockVersions {
            versions: {
                let mut m = HashMap::new();
                m.insert(
                    "serde".to_string(),
                    vec!["1.0.0".to_string(), "1.0.1".to_string()],
                );
                m
            },
        };

        assert_eq!(versions.resolve("serde"), Some("1.0.0".to_string()));
        assert_eq!(versions.resolve("missing"), None);
    }

    type VersionIndex = HashMap<String, Vec<String>>;

    fn typed_and_reference(content: &str) -> (Option<VersionIndex>, Option<VersionIndex>) {
        (
            CargoLockVersions::from_lock_str(content).map(|lock| lock.versions),
            CargoLockVersions::parse_reference(content).map(|lock| lock.versions),
        )
    }

    fn expected_map(entries: &[(&str, &[&str])]) -> VersionIndex {
        entries
            .iter()
            .map(|(name, versions)| {
                (
                    (*name).to_string(),
                    versions.iter().map(|v| (*v).to_string()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn cargo_lock_typed_parse_keeps_duplicate_name_versions_in_lockfile_order() {
        let content = r#"
version = 4

[[package]]
name = "syn"
version = "2.0.100"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "abc"
dependencies = ["proc-macro2", "quote"]

[[package]]
name = "serde"
version = "1.0.200"

[[package]]
name = "syn"
version = "1.0.109"

[[package]]
name = "syn"
version = "2.0.50"

[metadata]
"checksum syn 1.0.109" = "def"
"#;

        let (typed, reference) = typed_and_reference(content);

        let expected = expected_map(&[
            ("syn", &["2.0.100", "1.0.109", "2.0.50"]),
            ("serde", &["1.0.200"]),
        ]);
        assert_eq!(typed.as_ref(), Some(&expected));
        assert_eq!(reference.as_ref(), Some(&expected));
        let typed_lock = CargoLockVersions::from_lock_str(content).expect("valid TOML");
        assert_eq!(typed_lock.resolve("syn"), Some("2.0.100".to_string()));
    }

    #[test]
    fn cargo_lock_typed_parse_skips_malformed_entries_like_reference() {
        let content = r#"
package = [
    { version = "1.0.0" },
    { name = "int-version", version = 3 },
    { name = 7, version = "1.0.0" },
    { name = "table-version", version = { major = 1 } },
    { name = "date-version", version = 1979-05-27 },
    "not-a-table",
    42,
    ["nested", "array"],
    1979-05-27,
    { name = "no-version" },
    { name = "kept", version = "0.1.0", checksum = "abc" },
]
"#;

        let (typed, reference) = typed_and_reference(content);

        let expected = expected_map(&[("kept", &["0.1.0"])]);
        assert_eq!(typed.as_ref(), Some(&expected));
        assert_eq!(reference.as_ref(), Some(&expected));
    }

    #[test]
    fn cargo_lock_typed_parse_treats_non_array_package_as_empty_like_reference() {
        for content in [
            "version = 4\n",
            "package = \"serde\"\n",
            "package = 1\n",
            "package = 1979-05-27\n",
            "[package]\nname = \"serde\"\nversion = \"1.0.0\"\n",
        ] {
            let (typed, reference) = typed_and_reference(content);

            assert_eq!(typed, Some(HashMap::new()), "typed parse of {content:?}");
            assert_eq!(
                reference,
                Some(HashMap::new()),
                "reference parse of {content:?}"
            );
        }
    }

    #[test]
    fn cargo_lock_typed_parse_rejects_invalid_toml_like_reference() {
        for content in [
            "[[package]\nname = \"serde\"\n",
            "[[package]]\nname = \"serde\"\nname = \"dup\"\n",
            "package = [",
        ] {
            let (typed, reference) = typed_and_reference(content);

            assert_eq!(typed, None, "typed parse of {content:?}");
            assert_eq!(reference, None, "reference parse of {content:?}");
        }
    }

    #[test]
    fn cargo_lock_typed_parse_matches_reference_on_workspace_lockfile() {
        let content = include_str!("../../../../../Cargo.lock");

        let (typed, reference) = typed_and_reference(content);

        let typed = typed.expect("workspace Cargo.lock parses");
        assert!(
            typed.contains_key("sniff"),
            "workspace member missing from typed index"
        );
        assert_eq!(Some(typed), reference);
    }
}
