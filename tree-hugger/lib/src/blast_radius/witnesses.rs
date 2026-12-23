//! The code evidence a repository report decides brackets from: per
//! changed Rust package its changed declarations and export delta, per
//! changed declaration the tests and cross-package dependents it reaches
//! with one shortest witness each, and per changed path the input reads
//! that name it. Built by [`repository_facts`](super::repository_facts);
//! user contract: `tree-hugger/docs/repository-facts.md`.

use serde::Serialize;

use super::repository::PackageOwner;
use super::{LedgerChangeKind, TestPlacement};
use crate::change::{ChangeClass, ChangeKind};
use crate::package::checkout::GitPath;
use crate::package::manifest::{CargoDependencyKind, CargoTargetKind};
use crate::package::references::input_reads::{ReadKind, ReadOwner, ReadRole, ReadTarget};
use crate::package::references::{DependentOwner, EvidenceSite};
use crate::shared::{SymbolKindV2, TextSpan};

pub use crate::package::references::rust::dependencies::EdgeLimitKind;
pub use crate::package::references::rust::exports::ExportLimit;

/// How strongly a test or dependent is tied to the change. Ordered
/// strongest first; this is the report's tie-break order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    /// The test is itself the change (added or modified).
    ChangedTest,
    Established,
    Resolved,
    NameOnly,
}

/// What kind of evidence selected a test. One shortest witness is kept per
/// test placement and kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WitnessKind {
    /// The changed declaration is the test.
    ChangedTest,
    /// A chain of references, possibly across packages.
    Reference,
    /// An ownerless reference site in the test's file and placement.
    FileFallback,
    /// The test reads the changed path, itself or through the helpers it
    /// calls.
    InputRead,
}

/// One package boundary a witness crossed, consumer first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackageCrossing {
    /// Repository-relative manifest of the package whose code wrote the use.
    pub consumer: String,
    /// The extern crate name the consumer wrote (a renamed dependency's
    /// key).
    pub alias: String,
    /// Repository-relative manifest of the package it binds into.
    pub provider: String,
    pub dependency: CargoDependencyKind,
    /// The JSON Pointer of the dependency declaration in the consumer's
    /// manifest.
    pub pointer: String,
}

/// One step of a witness, from the change toward the test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WitnessStep {
    /// The file holding the site.
    pub path: GitPath,
    /// `None` for an ownerless site.
    pub owner: Option<DependentOwner>,
    /// The owner's declaration span, or the ownerless region's span.
    pub span: TextSpan,
    /// The reference site. Its `route` paths are file identities.
    pub site: EvidenceSite,
    /// A surviving use of a removed declaration.
    pub dangling: bool,
    /// The package boundaries this step crossed; empty within a package.
    pub crossings: Vec<PackageCrossing>,
    /// The dependency condition that kept a crossing a lead.
    pub edge_limit: Option<EdgeLimitKind>,
}

/// One test a change or changed input reaches, in one placement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WitnessedTest {
    /// The package the test is in (current ownership).
    pub package: Option<PackageOwner>,
    pub path: GitPath,
    pub owner: DependentOwner,
    pub span: TextSpan,
    pub kind: WitnessKind,
    pub proof: Proof,
    /// Reference steps from the change (0 for a changed test, or for a test
    /// that reads the changed path itself), crossings included.
    pub distance: usize,
    /// The shortest witness of this kind; empty at distance 0.
    pub witness: Vec<WitnessStep>,
    /// Always the current placement.
    pub placement: TestPlacement,
}

/// What limited one change's test search. Every counter is 0 when nothing
/// did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SearchGaps {
    /// Helpers reached at the depth bound whose callers were not searched.
    pub unexpanded_helpers: usize,
    /// Name-only helper sites the walk did not follow.
    pub name_only_helper_sites_unfollowed: usize,
    /// Ownerless sites whose tests were not found: no recognized test is in
    /// their file and placement, or the site is in another package.
    pub ownerless_sites_without_tests: usize,
    /// Reference sites whose module placement could not be proved.
    pub unresolved_placement_sites: usize,
}

/// A dependent of a change in another package than the change's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageDependent {
    /// The consumer package.
    pub package: Option<PackageOwner>,
    /// Steps from the change: 1 for a direct use of the changed declaration,
    /// more through in-package dependents first.
    pub distance: usize,
    pub proof: Proof,
    pub dangling: bool,
    pub path: GitPath,
    pub owner: Option<DependentOwner>,
    pub span: TextSpan,
    /// The steps from the change to the package that the consumer uses:
    /// empty for a direct use of the changed declaration.
    pub witness: Vec<WitnessStep>,
    /// One per evidence site, in source order, each with its crossings.
    pub sites: Vec<WitnessStep>,
}

/// One changed declaration and the code evidence it reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedEvidence {
    /// The declaring package: current ownership, base ownership for a
    /// removal.
    pub package: PackageOwner,
    /// The declaring file: current path, base path for a removal.
    pub path: GitPath,
    pub change: ChangeKind,
    pub classes: Vec<ChangeClass>,
    pub name: String,
    pub qualified_name: String,
    pub symbol_kind: SymbolKindV2,
    /// The declaration's span on its reported side.
    pub span: TextSpan,
    /// In report order: distance, proof, package manifest, path, span,
    /// target kind and name, runtime name.
    pub tests: Vec<WitnessedTest>,
    /// By distance, package manifest, path and span.
    pub dependents: Vec<PackageDependent>,
    pub gaps: SearchGaps,
}

/// How an exported path changed between the base and current library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportChangeKind {
    /// An exported non-test declaration appeared.
    Added,
    /// An exported non-test declaration disappeared.
    Removed,
    /// The exported declaration's header changed.
    SignatureChanged,
    /// The declaration exists on both sides but is exported on one only.
    VisibilityChanged,
    /// A `pub use` alias or re-export appeared.
    AliasAdded,
    /// A `pub use` alias or re-export disappeared.
    AliasRemoved,
    /// The path binds another item than it did.
    AliasRedirected,
}

/// What an exported path binds on one side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportBinding {
    Declaration { path: GitPath, qualified_name: String, kind: SymbolKindV2, span: TextSpan },
    /// Another crate's item, as the crate path written (`dep::item`).
    External { crate_path: String },
}

/// One change of a package's exported interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportChange {
    pub kind: ExportChangeKind,
    /// The path another crate writes, crate name first (`geo::Point`, or
    /// `geo::Point::norm` for a public member of an exported type).
    pub path: String,
    pub base: Option<ExportBinding>,
    pub current: Option<ExportBinding>,
    /// The tests reached through uses of the path, when its base binding no
    /// longer holds; empty for any other change, whose uses are those of
    /// the declaration's [`SeedEvidence`]. Ordered as [`SeedEvidence::tests`].
    pub tests: Vec<WitnessedTest>,
    /// The current uses, in other packages, that the base bound through the
    /// path, when its base binding no longer holds. `dangling` when the path
    /// binds nothing now; a redirected path still resolves, elsewhere.
    pub dependents: Vec<PackageDependent>,
}

/// One Rust package with a changed row, one that embeds (or may embed) a
/// changed file in shipped code, one a build input affects, or a dependent of those.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageEvidence {
    pub owner: PackageOwner,
    /// Whether a ledger row is owned by it on either side.
    pub changed: bool,
    /// Indexes into [`RepositoryFacts::seeds`](super::RepositoryFacts::seeds)
    /// of its changed declarations.
    pub seeds: Vec<usize>,
    /// By path then kind; computed for changed packages only.
    pub exports: Vec<ExportChange>,
    /// What may hide an export change; empty when both views were complete.
    pub export_limits: Vec<ExportLimit>,
    /// In-checkout packages whose manifests depend on it (current or base
    /// edges), by manifest.
    pub dependents: Vec<PackageOwner>,
}

/// Which side's code performs a read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadSide {
    Current,
    /// A base reader of a deleted path; its tests are placed through the
    /// same declaration in the working tree, when it survives.
    Base,
}

/// A whole test binary proposed where the target is proved but no test in
/// it could be narrowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryLead {
    pub package: String,
    pub kind: CargoTargetKind,
    pub target: Option<String>,
    /// The nextest filterset selecting the whole target; data, never a
    /// shell command.
    pub filter: String,
}

/// One input read naming a changed path, directly or through a document
/// that transcludes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadEvidence {
    /// The changed path.
    pub path: GitPath,
    pub change: LedgerChangeKind,
    pub side: ReadSide,
    /// The reader's package on its side.
    pub package: Option<PackageOwner>,
    pub reader: GitPath,
    pub owner: Option<ReadOwner>,
    /// The path literal.
    pub span: TextSpan,
    pub kind: ReadKind,
    pub directory_prefix: bool,
    pub targets: Vec<ReadTarget>,
    /// `test_read` when a placed test reads it, itself or through a helper,
    /// or a test target is proved; else the read's own role.
    pub role: ReadRole,
    /// Whether the reading declaration's callers were searched. `false` for
    /// a read outside any declaration, and for one whose declaration is gone
    /// ([`Self::reader_removed`]): `tests` and `dependents` are then empty
    /// without having been looked for.
    pub followed: bool,
    /// The declaration was followed, but `dependents` may miss other
    /// packages: the reader's own package uses it, or a helper reached from
    /// it, by name only or outside any declaration, or one of them can be used
    /// without its name being written (a trait implementation's method, a
    /// module, an exported macro). Uses from tests and imports do not count,
    /// nor does the depth bound.
    pub callers_uncertain: bool,
    /// Tests that read it, each with kind [`WitnessKind::InputRead`]. A test
    /// may be in another package than the reader.
    pub tests: Vec<WitnessedTest>,
    /// Uses of the reading declaration in other packages, as
    /// [`SeedEvidence::dependents`].
    pub dependents: Vec<PackageDependent>,
    pub binary_leads: Vec<BinaryLead>,
    /// A base reader whose declaration is gone from the working tree: no
    /// test can be placed for it. `false`, with [`Self::followed`] `false`
    /// too, when several declarations there have its name (`#[cfg]` variants).
    pub reader_removed: bool,
    /// An embed that may be part of the shipped product: see
    /// [`InputRead::may_ship`](crate::package::references::input_reads::InputRead::may_ship).
    pub may_ship: bool,
    /// For a read of a document that transcludes [`Self::path`], the
    /// transclusion chain from that document (first) to the one including
    /// the path directly (last); empty for a direct read.
    pub through: Vec<GitPath>,
}
