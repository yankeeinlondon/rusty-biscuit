//! The version 1 repository blast-radius report: the one serialized shape
//! that `claudine blast-radius --json` prints and `blast_radius()` returns.
//!
//! Every path is repository-relative with `/` separators, and
//! [`BlastRadiusReport::normalize`] puts every collection in its documented
//! order, so equal facts serialize to equal bytes whatever order a provider
//! produced them in. Empty collections serialize as `[]` and unknown values
//! as `null`; no field is ever omitted.

use std::cmp::Ordering;

use serde::{Serialize, Serializer};

use crate::markdown::compose::expression::Diagnostic;

/// The `version` of this report shape. Tree Hugger's package-level report
/// keeps its own version.
pub const REPORT_VERSION: u32 = 1;

/// What changed between a pinned Git base and the working tree, which tests
/// to run in which bracket, which documents to review, what was searched,
/// and the findings about authored `blast-radius` entries.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlastRadiusReport {
    pub version: ReportVersion,
    pub base: ReportBase,
    /// One row per logical file change; a move is one row with both sides.
    pub changes: Vec<ChangeRow>,
    pub brackets: Vec<BracketEntry>,
    pub documents: Vec<DocumentRow>,
    /// What each stage searched, including stages that found nothing; an
    /// empty list elsewhere means nothing only for the scopes recorded here
    /// as `searched`.
    pub coverage: Vec<CoverageRecord>,
    /// Located findings with registered codes and typed detail.
    pub diagnostics: Vec<Diagnostic>,
}

/// The report's `version` field: always [`REPORT_VERSION`], so a report
/// value cannot carry another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReportVersion;

impl Serialize for ReportVersion {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u32(REPORT_VERSION)
    }
}

/// The comparison base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportBase {
    /// The base as the caller named it: `head`, `upstream`, `default`, or the
    /// reference token exactly as written.
    pub requested: String,
    /// Full hex id of the pinned base commit; `null` only for `head` on an
    /// unborn `HEAD`, whose base is the empty tree.
    pub commit: Option<String>,
}

/// How a file differs between the base and the working tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChangeStatus {
    Added,
    Deleted,
    Modified,
    /// Git or exact-content pairing joined a base path to a current path.
    Moved,
}

/// One logical file change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangeRow {
    pub status: FileChangeStatus,
    /// The working-tree side; `null` for a deletion.
    pub current: Option<ChangeSide>,
    /// The base side; `null` for an addition.
    pub base: Option<ChangeSide>,
    /// Tree Hugger's language token (`rust`, `typescript`, `c_sharp`, …);
    /// `null` for a file no language claims.
    pub language: Option<String>,
    /// Whether the declarations were compared, and why not.
    pub analysis: FileAnalysis,
    pub declarations: Vec<DeclarationChange>,
}

/// One side of a file change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangeSide {
    pub path: String,
    /// The package that owns the path on this side; `null` for an unowned
    /// path. A deleted file's owner comes from the base tree.
    pub owner: Option<PackageRef>,
}

/// Why a changed file's declarations were or were not compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAnalysis {
    /// Both sides that exist were parsed and matched.
    Compared,
    /// No language claims the file (a document, a fixture, a manifest).
    NotSource,
    /// The language is recognized but this build omits its grammar.
    GrammarUnavailable,
    /// A side could not be read.
    Unreadable,
    /// A side could not be parsed.
    ParseFailed,
}

/// What happened to a declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclarationChangeKind {
    Added,
    Removed,
    Modified,
}

/// Which part of a modified declaration differs, as Tree Hugger classifies
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeClass {
    Signature,
    Body,
    Docs,
    Formatting,
}

/// One changed declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeclarationChange {
    /// The qualified name as an author writes it in `blast-radius`
    /// (`UserEvent::title`).
    pub qualified_name: String,
    /// Tree Hugger's declaration kind token (`function`, `struct`, …).
    pub kind: String,
    pub change: DeclarationChangeKind,
    /// Empty for an addition or removal.
    pub classes: Vec<ChangeClass>,
    /// Exported from its package on the side the change is reported from.
    pub exported: bool,
    /// A test or test-only declaration.
    pub test: bool,
    /// Whether the change alters the package's shared interface: an exported
    /// non-test declaration added, removed, or changed in signature or
    /// visibility.
    pub interface_changed: bool,
    /// Its span in the working tree; `null` for a removal.
    pub current: Option<SourceRange>,
    /// Its span at the base; `null` for an addition.
    pub base: Option<SourceRange>,
}

/// A one-based line and column range; columns count characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct SourceRange {
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

/// A path and, where one is proven, a range in it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct SourceLocation {
    pub path: String,
    pub range: Option<SourceRange>,
}

/// A package, by manifest identity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct PackageRef {
    /// The manifest path (`darkmatter/lib/Cargo.toml`); what identifies the
    /// package, since two packages can share a name.
    pub manifest: String,
    pub name: String,
    /// The enclosing package area (`darkmatter`); `null` outside any area.
    pub area: Option<String>,
}

/// The three test brackets, run in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bracket {
    /// Tests the changed declarations reach inside their packages.
    ChangedSymbols,
    /// Every changed package in full, plus focused runs of outside readers
    /// of a changed input.
    ChangedPackages,
    /// Packages that depend on a changed shared interface.
    Dependents,
}

/// Serialized as the bracket's number: `1`, `2`, or `3`.
impl Serialize for Bracket {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(match self {
            Self::ChangedSymbols => 1,
            Self::ChangedPackages => 2,
            Self::Dependents => 3,
        })
    }
}

/// What a bracket entry proposes to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    /// Selected tests of one package.
    Narrowed,
    /// The package's whole suite.
    FullPackage,
    /// Tests outside the changed packages that read a changed input.
    ChangedInput,
}

/// Whether an entry should run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Proposed,
    Skipped,
    /// A person or agent must decide: no trusted selector, or the evidence
    /// is incomplete.
    NeedsReview,
}

/// One proposed, skipped, or unresolved run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BracketEntry {
    pub bracket: Bracket,
    pub run: RunKind,
    pub status: RunStatus,
    pub package: PackageRef,
    /// Where this repository's `just test` recipes run for the package: the
    /// nearest enclosing area that has one. `null` where none applies; the
    /// selectors still carry the runner identity.
    pub launch_directory: Option<String>,
    /// Whether the package's shared interface changed; set on package rows
    /// (bracket 2), `null` elsewhere.
    pub seam: Option<SeamDecision>,
    pub candidates: Vec<TestCandidate>,
    /// Bracket 3 only: uses of a changed interface in this package that no
    /// selected test reaches, one witness per using declaration, its last
    /// step the use. With reason `evidence_incomplete` they are leads (a use
    /// by name only, or of a declaration that may not be exported), otherwise
    /// proven. A use already shown as a candidate's
    /// evidence is not repeated.
    pub uses: Vec<Witness>,
    /// Why the entry is skipped or needs review; `null` for a proposal.
    pub reason: Option<EntryReason>,
}

/// Why a bracket entry is not simply proposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryReason {
    /// The shared interface did not change, so dependents are not run.
    SeamUnchanged,
    /// Already covered by a bracket 2 full run.
    CoveredByFullRun,
    /// The package is affected, but no test that shows it has a trusted
    /// selector: none was found, or none can be placed.
    NoTrustedSelector,
    /// Inspection was incomplete, or part of the change names no symbol
    /// whose uses could be searched for, so the decision is left open.
    EvidenceIncomplete,
    /// The package exceeds the full-run ceiling for a dependent.
    TooLargeForFullRun,
}

/// A package's shared-interface decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SeamDecision {
    pub state: SeamState,
    /// Every change that set `state` to `changed`; empty otherwise.
    pub triggers: Vec<SeamTrigger>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SeamState {
    Changed,
    Unchanged,
    /// Incomplete inspection could hide a trigger and none was proven.
    Undetermined,
}

/// One change that altered a package's shared interface.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct SeamTrigger {
    pub kind: SeamTriggerKind,
    pub path: String,
    /// The declaration, for a declaration trigger; `null` otherwise.
    pub declaration: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SeamTriggerKind {
    /// An exported non-test declaration added, removed, or changed in
    /// signature or visibility.
    ExportedDeclaration,
    /// A public alias or re-export added, removed, or redirected.
    PublicReexport,
    /// An existing integration test changed or removed.
    IntegrationTest,
    /// A golden file or snapshot changed.
    GoldenInput,
    /// A template, schema, or other file embedded in shipped code changed.
    ShippedEmbed,
}

/// How strongly a candidate test is tied to the change. Ordered strongest
/// first; at equal distance the stronger proof sorts first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    /// The test itself changed (distance 0).
    ChangedTest,
    Established,
    Resolved,
    /// A reference by name only; a lead, not a proof.
    NameOnly,
    /// The test reads a changed file; it has no numbered distance.
    FileRead,
}

/// One test, or test family, a run would select.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestCandidate {
    /// Reference steps from the change; `0` for a changed test, `null` for
    /// a candidate reached only by a file read (those sort after every
    /// numbered distance).
    pub distance: Option<usize>,
    pub proof: Proof,
    pub selector: Selector,
    /// The test's declaration.
    pub source: SourceLocation,
    /// The shortest witness for each kind of evidence that reached the test.
    pub evidence: Vec<Witness>,
}

/// A runnable selector under the runner that runs it, or the reason there
/// is none.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(tag = "runner", rename_all = "snake_case")]
pub enum Selector {
    Nextest(NextestSelector),
    /// No runnable placement; the known runner facts stay visible.
    Unplaced {
        reason: UnplacedReason,
        nextest: Option<NextestSelector>,
    },
}

/// A nextest selection; every field is `null` only in an unplaced selector.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct NextestSelector {
    /// The Cargo package name.
    pub package: Option<String>,
    /// The target kind (`lib`, `test`, `bin`, …).
    pub target_kind: Option<String>,
    /// The binary name as nextest spells it.
    pub target_name: Option<String>,
    /// The crate-relative runtime name (`checks::parses`).
    pub test_name: Option<String>,
    pub name_match: Option<NameMatch>,
    /// The nextest filterset expression; data, never a shell command.
    pub filter: Option<String>,
}

/// How [`NextestSelector::test_name`] selects runtime names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NameMatch {
    /// Exactly the name.
    Exact,
    /// The name and every case below it (`name::…`), such as a
    /// parameterized family.
    Family,
    /// Every test of the binary.
    WholeBinary,
}

/// Why a test has no runnable selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnplacedReason {
    /// The test's target could not be proven.
    UnprovenTarget,
    /// The test's language has no test runner support yet.
    UnsupportedLanguage,
    /// The target needs features the default build does not enable.
    RequiredFeatures,
    /// A custom harness owns the target's `main`.
    CustomHarness,
    /// The runner identity cannot be addressed uniquely.
    Ambiguous,
}

/// The evidence path that reached a test.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Witness {
    pub kind: WitnessKind,
    /// From the change toward the test; empty for a changed test.
    pub steps: Vec<WitnessStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WitnessKind {
    ChangedTest,
    Reference,
    /// A declaration reads the changed file (`include_str!`, a root join).
    FileRead,
    /// A document the test reads transcludes the changed file.
    Transclusion,
}

/// One site on a witness path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct WitnessStep {
    pub location: SourceLocation,
    /// The qualified name of the declaration holding the site; `null` for an
    /// ownerless site.
    pub owner: Option<String>,
    /// A surviving use of a removed declaration.
    pub dangling: bool,
}

/// A document that may need an edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DocumentRow {
    pub path: String,
    /// Every reason, declared and inferred, on one row.
    pub reasons: Vec<DocumentReason>,
}

/// Why a document is listed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct DocumentReason {
    pub kind: DocumentReasonKind,
    /// The authored entry, link target, or code span, as written.
    pub target: String,
    /// The changed path the reason matched.
    pub matched_path: Option<String>,
    /// The changed declaration the reason matched.
    pub matched_declaration: Option<String>,
    /// Where in the document the reason is written.
    pub location: Option<SourceRange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentReasonKind {
    /// A `blast-radius` entry names a changed declaration.
    DeclaredSymbol,
    /// A `blast-radius` entry names a changed path or matches it by glob.
    DeclaredPath,
    /// A Markdown link to a changed file.
    Link,
    /// A static `::file` transclusion of a changed file, directly or through
    /// a chain.
    Transclusion,
    /// A uniquely matched qualified code span names a changed declaration.
    CodeSpan,
}

/// What one stage searched for one scope.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct CoverageRecord {
    pub stage: Stage,
    pub scope: CoverageScope,
    pub status: CoverageStatus,
    /// `null` exactly when `status` is `searched`.
    pub reason: Option<CoverageReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// The Git comparison and the change ledger.
    Changes,
    /// Declaration matching in changed files.
    Declarations,
    /// Reference search toward tests and dependents.
    References,
    /// Known file reads by tests and shipped embeds.
    InputReads,
    /// Shared-interface decisions and dependent search.
    Dependents,
    /// Document scanning and authored entries.
    Documents,
}

/// The scope a coverage record is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoverageScope {
    Repository,
    Package { manifest: String },
    Path { path: String },
    DocumentRoot { path: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageStatus {
    Searched,
    Skipped,
    Limited,
}

/// Why a scope was skipped or limited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageReason {
    /// The reference search stopped at the requested depth with candidates
    /// left unseen.
    DepthTruncated,
    /// Test selection does not support the language yet.
    UnsupportedLanguage,
    /// The build omits the language's grammar.
    GrammarUnavailable,
    /// A source or document could not be read.
    ReadFailed,
    ReadDenied,
    ParseFailed,
    ManifestInvalid,
    /// A reached test has no runnable selector.
    UnplacedSelector,
    /// Consumers outside this repository are never searched.
    OutsideRepository,
    /// The input-read rules could not be applied.
    InputRulesUnavailable,
    /// The shared interface did not change, so the stage did not run.
    SeamUnchanged,
    /// The caller turned the stage off (`document_roots: []`).
    Disabled,
    /// Package configuration (features, module paths, build scripts)
    /// limited what the reference resolver could prove.
    ConfigLimited,
    /// A Cargo dependency declaration proves no edge (optional, registry,
    /// target-conditional, …), so uses across it are leads at most.
    DependencyEdgeLimited,
    /// A package on a cross-package route had a source that could not be
    /// read or parsed cleanly.
    IncompleteSources,
    /// A provider on a cross-package route was not captured.
    ProviderNotCaptured,
    /// The package's export view is incomplete (a glob re-export, an item
    /// macro, an unresolved path), so an interface change could hide there.
    ExportsLimited,
}

impl BlastRadiusReport {
    /// An empty report against `base`: no changes, entries, documents,
    /// coverage, or findings.
    pub fn new(base: ReportBase) -> Self {
        Self {
            version: ReportVersion,
            base,
            changes: Vec::new(),
            brackets: Vec::new(),
            documents: Vec::new(),
            coverage: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    /// Puts every collection in report order:
    ///
    /// - `changes` by current path (base path for a deletion), then base
    ///   path; declarations by qualified name, kind, change, then base span
    /// - `brackets` by bracket, package manifest, run kind; candidates by
    ///   numbered distance (a file-read-only candidate after all of them),
    ///   proof, package manifest, runner selector, then source location;
    ///   uses by witness kind, then step locations
    /// - `documents` by path; reasons by location, kind, then target
    /// - `coverage` by stage, scope, status, then reason
    /// - `diagnostics` by file, line, column, code, then message
    ///
    /// Exact duplicates are removed from `coverage` and from sets of
    /// witnesses, triggers, and reasons.
    pub fn normalize(&mut self) {
        for change in &mut self.changes {
            change.declarations.sort_by(|a, b| {
                (&a.qualified_name, &a.kind, a.change, a.base, a.current)
                    .cmp(&(&b.qualified_name, &b.kind, b.change, b.base, b.current))
            });
            for declaration in &mut change.declarations {
                declaration.classes.sort();
                declaration.classes.dedup();
            }
        }
        self.changes.sort_by(|a, b| change_key(a).cmp(&change_key(b)));

        for entry in &mut self.brackets {
            for candidate in &mut entry.candidates {
                candidate.evidence.sort();
                candidate.evidence.dedup();
            }
            entry.candidates.sort_by(candidate_order);
            entry.uses.sort();
            entry.uses.dedup();
            if let Some(seam) = &mut entry.seam {
                seam.triggers.sort();
                seam.triggers.dedup();
            }
        }
        self.brackets.sort_by(|a, b| {
            (a.bracket, &a.package, a.run, a.status).cmp(&(b.bracket, &b.package, b.run, b.status))
        });

        for document in &mut self.documents {
            document.reasons.sort_by(|a, b| {
                (a.location, a.kind, &a.target, &a.matched_path, &a.matched_declaration)
                    .cmp(&(b.location, b.kind, &b.target, &b.matched_path, &b.matched_declaration))
            });
            document.reasons.dedup();
        }
        self.documents.sort_by(|a, b| a.path.cmp(&b.path));

        self.coverage.sort();
        self.coverage.dedup();

        self.diagnostics.sort_by(|a, b| diagnostic_key(a).cmp(&diagnostic_key(b)));
    }

    /// [`normalize`](Self::normalize)d.
    pub fn normalized(mut self) -> Self {
        self.normalize();
        self
    }
}

fn change_key(change: &ChangeRow) -> (Option<&str>, Option<&str>) {
    let current = change.current.as_ref().map(|side| side.path.as_str());
    let base = change.base.as_ref().map(|side| side.path.as_str());
    (current.or(base), base)
}

/// Candidate order within one bracket entry, whose package they share.
fn candidate_order(a: &TestCandidate, b: &TestCandidate) -> Ordering {
    // `None` (file-read only) sorts after every numbered distance.
    let distance = |candidate: &TestCandidate| (candidate.distance.is_none(), candidate.distance);
    (distance(a), a.proof, &a.selector, &a.source).cmp(&(distance(b), b.proof, &b.selector, &b.source))
}

fn diagnostic_key(diagnostic: &Diagnostic) -> (Option<String>, Option<usize>, Option<usize>, &str, &str) {
    let source = diagnostic.source.as_ref();
    (
        source.and_then(|source| source.file.as_ref()).map(|file| file.to_string_lossy().replace('\\', "/")),
        source.and_then(|source| source.line),
        source.and_then(|source| source.column),
        diagnostic.code.as_str(),
        diagnostic.message.as_str(),
    )
}
