//! Pins the trial's inputs to one commit and classifies its paths.
//!
//! Every count comes from the pinned commit's tree, never from today's disk:
//! repository-wide counts read entry metadata alone (names, kinds and the
//! base's own ignore files), and only the sample scope's source blobs are
//! opened, through [`PackageInventory::capture_base`]. The same
//! classification gives the sample's counts and the repository-wide
//! denominators an estimate scales by.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::ProgrammingLanguage;
use crate::package::capture::BaseTree;
use crate::package::checkout::{
    ChangeRequestError, ChangedBase, ChangedCheckout, CommittedEntryKind, StatusPolicy,
};
use crate::package::references::{PackageInventory, PackageScope, ScopeKind};
use crate::package::tree_package::MANIFESTS;
use crate::scanner::{HistoricalIgnores, SourceSelection};

/// One row of Sniff's package table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackageRow {
    /// Checkout-relative, `/`-separated.
    pub relative: String,
    pub name: String,
    /// The package area's checkout-relative path; empty outside an area.
    pub area: String,
}

/// What [`pin`] is asked to pin.
#[derive(Debug, Clone)]
pub struct PinRequest {
    /// Any directory inside the checkout.
    pub start: PathBuf,
    /// The full commit hash `git rev-parse HEAD` printed.
    pub revision: String,
    pub packages: Vec<PackageRow>,
    /// Checkout-relative roots of the package scopes whose source blobs are
    /// captured (the size and upkeep sample).
    pub samples: Vec<String>,
}

/// Why a pinned path is, or is not, an analyzed source of its scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PathClass {
    /// A regular file of a supported language the scanner admits.
    Eligible,
    /// A regular file whose name maps to no supported language.
    Unsupported,
    /// A supported file the scanner's default exclusions or the base's
    /// ignore files exclude.
    Ignored,
    /// Under a directory below its scope root that starts another package
    /// or checkout (a manifest, `.git`, or a submodule) and is no Sniff
    /// package itself.
    NestedBoundary,
    /// A symbolic link; the scanner never follows one.
    Symlink,
    /// A name this host cannot spell, or (sample scopes only) a captured
    /// blob that is not a readable source.
    Inaccessible,
}

/// Counts per [`PathClass`], plus eligible paths per language.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ClassCounts {
    pub classes: BTreeMap<PathClass, usize>,
    pub eligible_by_language: BTreeMap<String, usize>,
}

impl ClassCounts {
    fn add(&mut self, class: PathClass, language: Option<ProgrammingLanguage>) {
        *self.classes.entry(class).or_default() += 1;
        if class == PathClass::Eligible
            && let Some(language) = language
        {
            *self.eligible_by_language.entry(language.query_name().to_string()).or_default() += 1;
        }
    }

    fn merge(&mut self, other: &Self) {
        for (class, count) in &other.classes {
            *self.classes.entry(*class).or_default() += count;
        }
        for (language, count) in &other.eligible_by_language {
            *self.eligible_by_language.entry(language.clone()).or_default() += count;
        }
    }

    /// The count of `class`.
    pub fn get(&self, class: PathClass) -> usize {
        self.classes.get(&class).copied().unwrap_or(0)
    }
}

/// Which kind of scope owns a path: the deepest Sniff package containing
/// it, else the deepest package area (child areas and packages excluded),
/// else the checkout's own residual directory scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OwnerKind {
    Package,
    Area,
    Checkout,
}

/// The counts of one owning scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScopeCounts {
    pub kind: OwnerKind,
    /// Checkout-relative root; empty for the checkout.
    pub relative: String,
    /// The package's area, or the area itself; empty for none.
    pub area: String,
    pub counts: ClassCounts,
}

/// A path the classification excluded that could change an exact answer,
/// so a result over its scope must carry a coverage limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExcludedInput {
    /// A path, or for a nested boundary its directory.
    pub path: String,
    pub class: PathClass,
    /// Source-named paths the entry stands for.
    pub sources: usize,
    pub reason: &'static str,
}

/// A sample scope captured from the pinned tree's blobs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SampleCapture {
    pub relative: String,
    /// Sources [`PackageInventory::capture_base`] admitted and read.
    pub analyzed: usize,
    pub analyzed_by_language: BTreeMap<String, usize>,
    /// Admitted blobs that are not readable sources.
    pub inaccessible: Vec<String>,
    pub source_bytes: u64,
    /// Configuration files captured at the root.
    pub config_files: Vec<String>,
    /// `analyzed + inaccessible` equals the metadata pass's eligible count.
    pub matches_metadata: bool,
}

/// Everything [`pin`] recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PinReport {
    pub revision: String,
    /// The pinned base Git resolved (must equal `revision`).
    pub base_commit: Option<String>,
    pub checkout_root: PathBuf,
    /// Tree entries read (files, symbolic links and submodules).
    pub entries: usize,
    pub totals: ClassCounts,
    /// Per owning scope, in checkout-relative order.
    pub scopes: Vec<ScopeCounts>,
    /// Per package area: its packages plus its residual scope.
    pub areas: BTreeMap<String, ClassCounts>,
    pub excluded_inputs: Vec<ExcludedInput>,
    pub samples: Vec<SampleCapture>,
}

/// Pins `request.revision` and classifies every path of its tree.
///
/// ## Errors
///
/// A preflight, base-tree, ignore-rule or blob read failure.
pub fn pin(request: &PinRequest) -> Result<PinReport, ChangeRequestError> {
    let checkout = ChangedCheckout::preflight(
        &request.start,
        ChangedBase::Reference(request.revision.clone()),
        StatusPolicy::Symbols,
    )?;
    let base_commit = checkout.base().and_then(|base| base.commit_id.clone());
    let tree = BaseTree::open(&checkout)?.ok_or(ChangeRequestError::BaseNotPinned)?;
    let root = tree.root().to_path_buf();
    let snapshot = tree.snapshot();
    let entries = snapshot.entries_under(None).map_err(|source| ChangeRequestError::BaseRead {
        path: String::new(),
        source,
    })?;

    let owners = Owners::new(&request.packages);
    // Directories (checkout-relative) that start another package or checkout.
    let mut boundaries: Vec<String> = Vec::new();
    for entry in &entries {
        let Ok(text) = std::str::from_utf8(entry.path.as_bytes()) else { continue };
        if matches!(entry.kind, CommittedEntryKind::Submodule) {
            boundaries.push(text.to_string());
            continue;
        }
        let (dir, name) = text.rsplit_once('/').unwrap_or(("", text));
        if name == ".git" || MANIFESTS.contains(&name) {
            boundaries.push(dir.to_string());
        }
    }
    boundaries.sort();
    boundaries.dedup();

    let mut selections: HashMap<String, (SourceSelection, HistoricalIgnores)> = HashMap::new();
    let mut scopes: BTreeMap<(String, OwnerKind), ScopeCounts> = BTreeMap::new();
    let mut excluded_inputs = Vec::new();
    // Source-named paths per nested boundary no Sniff package owns.
    let mut unowned: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &entries {
        let Ok(text) = std::str::from_utf8(entry.path.as_bytes()) else {
            excluded_inputs.push(ExcludedInput {
                path: entry.path.escaped(),
                class: PathClass::Inaccessible,
                sources: 1,
                reason: "name is not UTF-8",
            });
            let (kind, relative, area) = owners.owner(&String::from_utf8_lossy(entry.path.as_bytes()));
            scope_counts(&mut scopes, kind, relative, area).counts.add(PathClass::Inaccessible, None);
            continue;
        };
        let (kind, relative, area) = owners.owner(text);
        let language = ProgrammingLanguage::from_path(Path::new(text));
        let boundary = boundary_below(&boundaries, &relative, text);
        let mut admitted = || -> Result<bool, ChangeRequestError> {
            let (selection, ignores) = match selections.entry(relative.clone()) {
                std::collections::hash_map::Entry::Occupied(slot) => slot.into_mut(),
                std::collections::hash_map::Entry::Vacant(slot) => {
                    let scope_root = join(&root, &relative);
                    let ignores = HistoricalIgnores::capture(&root, tree.common_dir(), &scope_root)?;
                    slot.insert((SourceSelection { root: scope_root, ..SourceSelection::default() }, ignores))
                }
            };
            selection.admits_deleted(&entry.path, snapshot, ignores)
        };
        let class = match entry.kind {
            CommittedEntryKind::Symlink => PathClass::Symlink,
            CommittedEntryKind::Submodule => PathClass::NestedBoundary,
            _ if boundary.is_some() => {
                // Only a source the scanner would otherwise admit is unseen
                // because of the boundary; a fixture tree is excluded anyway.
                if let (Some(boundary), Some(_)) = (boundary, language)
                    && admitted()?
                {
                    *unowned.entry(boundary.to_string()).or_default() += 1;
                }
                PathClass::NestedBoundary
            }
            _ if language.is_none() => PathClass::Unsupported,
            _ if admitted()? => PathClass::Eligible,
            _ => PathClass::Ignored,
        };
        if language.is_some() && matches!(class, PathClass::Symlink) {
            excluded_inputs.push(ExcludedInput {
                path: text.to_string(),
                class,
                sources: 1,
                reason: "a source-named symbolic link is never followed; a module path through it is unproven",
            });
        }
        if matches!(entry.kind, CommittedEntryKind::Submodule) {
            excluded_inputs.push(ExcludedInput {
                path: text.to_string(),
                class,
                sources: 0,
                reason: "a submodule's sources are another checkout's",
            });
        }
        scope_counts(&mut scopes, kind, relative, area).counts.add(class, language);
    }
    for (path, sources) in unowned {
        excluded_inputs.push(ExcludedInput {
            path,
            class: PathClass::NestedBoundary,
            sources,
            reason: "a nested package no Sniff package row names: no scope admits its sources, so links from them are unseen",
        });
    }

    let mut totals = ClassCounts::default();
    let mut areas: BTreeMap<String, ClassCounts> = BTreeMap::new();
    for scope in scopes.values() {
        totals.merge(&scope.counts);
        if !scope.area.is_empty() {
            areas.entry(scope.area.clone()).or_default().merge(&scope.counts);
        }
    }
    let scopes: Vec<ScopeCounts> = scopes.into_values().collect();

    let mut samples = Vec::new();
    for sample in &request.samples {
        let metadata = scopes
            .iter()
            .find(|scope| scope.kind == OwnerKind::Package && &scope.relative == sample)
            .map(|scope| scope.counts.clone())
            .unwrap_or_default();
        samples.push(capture_sample(&tree, &root, &request.packages, sample, &metadata, &mut excluded_inputs)?);
    }

    Ok(PinReport {
        revision: request.revision.clone(),
        base_commit,
        checkout_root: root,
        entries: entries.len(),
        totals,
        scopes,
        areas,
        excluded_inputs,
        samples,
    })
}

fn scope_counts(
    scopes: &mut BTreeMap<(String, OwnerKind), ScopeCounts>,
    kind: OwnerKind,
    relative: String,
    area: String,
) -> &mut ScopeCounts {
    scopes.entry((relative.clone(), kind)).or_insert_with(|| ScopeCounts {
        kind,
        relative,
        area,
        counts: ClassCounts::default(),
    })
}

fn capture_sample(
    tree: &BaseTree,
    root: &Path,
    packages: &[PackageRow],
    relative: &str,
    metadata: &ClassCounts,
    excluded_inputs: &mut Vec<ExcludedInput>,
) -> Result<SampleCapture, ChangeRequestError> {
    let scope_root = join(root, relative);
    let row = packages.iter().find(|row| row.relative == relative);
    let manifest = tree.holds_cargo_manifest(&scope_root)?.then(|| scope_root.join("Cargo.toml"));
    let scope = PackageScope {
        kind: ScopeKind::Package,
        root: scope_root.clone(),
        name: row.map(|row| row.name.clone()),
        manifest,
    };
    let inventory = PackageInventory::capture_base(scope, tree, HashMap::new())?;
    let mut analyzed_by_language = BTreeMap::new();
    let mut source_bytes = 0u64;
    for file in &inventory.files {
        if let Some(language) = ProgrammingLanguage::from_path(&file.path) {
            *analyzed_by_language.entry(language.query_name().to_string()).or_default() += 1;
        }
        source_bytes += file.source.source().len() as u64;
    }
    let inaccessible: Vec<String> = inventory
        .inaccessible
        .iter()
        .map(|source| source.path.strip_prefix(root).unwrap_or(&source.path).to_string_lossy().replace('\\', "/"))
        .collect();
    for path in &inaccessible {
        excluded_inputs.push(ExcludedInput {
            path: path.clone(),
            class: PathClass::Inaccessible,
            sources: 1,
            reason: "an admitted source that cannot be read withholds every proof that depends on it",
        });
    }
    let config_files = inventory.config.files.keys().cloned().collect();
    Ok(SampleCapture {
        relative: relative.to_string(),
        analyzed: inventory.files.len(),
        analyzed_by_language,
        matches_metadata: inventory.files.len() + inaccessible.len() == metadata.get(PathClass::Eligible),
        inaccessible,
        source_bytes,
        config_files,
    })
}

/// `relative` (`/`-separated, possibly empty) joined onto `root`.
fn join(root: &Path, relative: &str) -> PathBuf {
    relative.split('/').filter(|part| !part.is_empty()).fold(root.to_path_buf(), |path, part| path.join(part))
}

/// The outermost boundary directory strictly below `scope` that holds
/// `path`, if any.
fn boundary_below<'a>(boundaries: &[String], scope: &str, path: &'a str) -> Option<&'a str> {
    let mut dir = path;
    let mut found = None;
    while let Some((parent, _)) = dir.rsplit_once('/') {
        dir = parent;
        if dir.len() <= scope.len() {
            break;
        }
        if boundaries.binary_search_by(|boundary| boundary.as_str().cmp(dir)).is_ok() {
            found = Some(dir);
        }
    }
    found
}

/// Sniff's package and area roots, for deepest-match assignment.
struct Owners {
    packages: Vec<(String, String)>,
    areas: Vec<String>,
}

impl Owners {
    fn new(rows: &[PackageRow]) -> Self {
        let packages: Vec<(String, String)> = rows.iter().map(|row| (row.relative.clone(), row.area.clone())).collect();
        let mut areas: Vec<String> = rows
            .iter()
            .map(|row| row.area.clone())
            .filter(|area| !area.is_empty() && !packages.iter().any(|(package, _)| package == area))
            .collect();
        areas.sort();
        areas.dedup();
        Self { packages, areas }
    }

    /// The owning scope of `path`: its kind, root and area.
    fn owner(&self, path: &str) -> (OwnerKind, String, String) {
        let contains =
            |root: &str| root.is_empty() || (path.starts_with(root) && path.as_bytes().get(root.len()) == Some(&b'/'));
        if let Some((relative, area)) =
            self.packages.iter().filter(|(root, _)| contains(root)).max_by_key(|(root, _)| root.len())
        {
            return (OwnerKind::Package, relative.clone(), area.clone());
        }
        if let Some(area) = self.areas.iter().filter(|root| contains(root)).max_by_key(|root| root.len()) {
            return (OwnerKind::Area, area.clone(), area.clone());
        }
        (OwnerKind::Checkout, String::new(), String::new())
    }
}
