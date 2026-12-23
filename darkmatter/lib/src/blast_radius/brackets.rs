//! Maps Tree Hugger's [`RepositoryFacts`] into the version 1 report's
//! `changes`, `brackets` and `coverage`. Pure: every byte it needs comes
//! from the facts or from the caller's two lookups, so the provider decides
//! what may be read.
//!
//! Package identity is the repository-relative manifest path throughout.
//! The bracket rules are documented in
//! `darkmatter/docs/topics/blast-radius-report.md`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use tree_hugger::blast_radius::{
    BinaryLead, CoverageEntry, CoverageReason as ThReason, CoverageScope as ThScope, CoverageStage,
    CoverageStatus as ThStatus, ExportBinding, ExportChangeKind, FileAnalysisStatus, LedgerChangeKind, LedgerRow,
    NameMatch as ThNameMatch, NextestPlacement, PackageDependent, PackageEvidence, PackageOwner, Proof as ThProof, ReadEvidence,
    RepositoryFacts, RunnerPlacement, SeedEvidence, TestPlacement, UnplacedReason as ThUnplaced, WitnessKind as ThWitnessKind,
    WitnessStep as ThStep, WitnessedTest,
};
use tree_hugger::change::{ChangeClass as ThClass, ChangeKind};
use tree_hugger::package::checkout::GitPath;
use tree_hugger::package::references::input_reads::ReadRole;
use tree_hugger::{ProgrammingLanguage, SymbolKindV2, TextSpan};

use super::report::{
    Bracket, BracketEntry, ChangeClass, ChangeRow, ChangeSide, CoverageReason, CoverageRecord, CoverageScope,
    CoverageStatus, DeclarationChange, DeclarationChangeKind, EntryReason, FileAnalysis, FileChangeStatus, NameMatch,
    NextestSelector, PackageRef, Proof, RunKind, RunStatus, SeamDecision, SeamState, SeamTrigger, SeamTriggerKind,
    Selector, SourceLocation, SourceRange, Stage, TestCandidate, UnplacedReason, Witness, WitnessKind, WitnessStep,
};

/// Directories, below a package, whose changed files are golden or
/// snapshot inputs by this repository's convention.
const GOLDEN_DIRS: [&str; 4] = ["tests/snapshots/", "tests/golden/", "tests/goldens/", "tests/l1/snapshots/"];

/// The report collections the facts decide.
#[derive(Debug, Default)]
pub(crate) struct Assembled {
    pub changes: Vec<ChangeRow>,
    pub brackets: Vec<BracketEntry>,
    pub coverage: Vec<CoverageRecord>,
}

/// What [`assemble`] may ask its caller.
pub(crate) struct Lookups<'a> {
    /// Where the package's `just test` recipes run (see
    /// [`BracketEntry::launch_directory`]).
    pub launch: &'a dyn Fn(&PackageOwner) -> Option<String>,
    /// The current bytes of an unchanged file a candidate or witness names,
    /// for character columns; `None` leaves that location without a range.
    pub text: &'a dyn Fn(&GitPath) -> Option<Vec<u8>>,
}

/// The report's changes, brackets and coverage for `facts`, in any order
/// ([`BlastRadiusReport::normalize`](super::BlastRadiusReport::normalize)
/// orders them).
pub(crate) fn assemble(facts: &RepositoryFacts, lookups: &Lookups<'_>) -> Assembled {
    let texts = Texts { facts, read: lookups.text, memo: RefCell::new(HashMap::new()) };
    let packages = Packages::new(facts);
    let mut coverage: BTreeSet<CoverageRecord> =
        facts.coverage.iter().map(|entry| coverage_record(entry, &packages)).collect();
    for row in &facts.changes {
        if let Some(language) = row.language
            && language != ProgrammingLanguage::Rust
        {
            coverage.insert(CoverageRecord {
                stage: Stage::References,
                scope: CoverageScope::Path { path: text_of(row.path()) },
                status: CoverageStatus::Skipped,
                reason: Some(CoverageReason::UnsupportedLanguage),
            });
        }
    }
    coverage.insert(CoverageRecord {
        stage: Stage::Dependents,
        scope: CoverageScope::Repository,
        status: CoverageStatus::Skipped,
        reason: Some(CoverageReason::OutsideRepository),
    });

    let changes = facts.changes.iter().map(|row| change_row(row, facts, &texts)).collect();

    let full = full_run_set(facts, &packages);
    let mut builder = Builder { texts: &texts, coverage: &mut coverage, entries: BTreeMap::new() };

    let seams: BTreeMap<String, Seam> =
        full.iter().map(|manifest| (manifest.clone(), seam(manifest, facts, &packages))).collect();
    let state = |provider: &str| seams.get(provider).map(|seam| seam.decision.state);

    // Bracket 1 candidates from the changed declarations, and what each
    // change to a package's interface reaches in its consumers.
    let mut consumers: BTreeMap<String, Consumer> = BTreeMap::new();
    for (at, seed) in facts.seeds.iter().enumerate() {
        let provider = manifest_of(&seed.package);
        // An incomplete inspection could hide an interface change behind any
        // changed declaration of the package.
        let interface = seams.get(&provider).is_some_and(|seam| seam.incomplete) || packages.exports(&provider, seed);
        for test in &seed.tests {
            let candidate = builder.seed_candidate(test);
            match test.package.as_ref().map(manifest_of) {
                Some(owner) if owner == provider => {
                    builder.add((Bracket::ChangedSymbols, RunKind::Narrowed, provider.clone()), candidate);
                }
                Some(owner) if interface => consumers.entry(owner).or_default().test(&provider, Change::Seed(at), candidate),
                _ => {}
            }
        }
        for (owner, dependent) in elsewhere(&seed.dependents, &provider) {
            let consumer = consumers.entry(owner).or_default();
            consumer.providers.insert(provider.clone());
            if interface {
                consumer.uses(&provider, Change::Seed(at), dependent.proof, builder.use_witness(WitnessKind::Reference, Vec::new(), dependent));
            }
        }
    }
    for package in &facts.packages {
        let provider = manifest_of(&package.owner);
        for dependent in &package.dependents {
            consumers.entry(manifest_of(dependent)).or_default().providers.insert(provider.clone());
        }
        for (at, export) in package.exports.iter().enumerate() {
            for test in &export.tests {
                if let Some(owner) = test.package.as_ref().map(manifest_of).filter(|owner| *owner != provider) {
                    let candidate = builder.seed_candidate(test);
                    consumers.entry(owner).or_default().test(&provider, Change::Export(at), candidate);
                }
            }
            for (owner, dependent) in elsewhere(&export.dependents, &provider) {
                let witness = builder.use_witness(WitnessKind::Reference, Vec::new(), dependent);
                consumers.entry(owner).or_default().uses(&provider, Change::Export(at), dependent.proof, witness);
            }
        }
    }

    // Bracket 1 and changed-input candidates from the readers of changed
    // paths. A test is filed under its own package, a whole-binary lead
    // under the reader's, whose target it is.
    for (at, read) in facts.reads.iter().enumerate() {
        let reader = read.package.as_ref().map(manifest_of);
        for test in &read.tests {
            let Some(owner) = test.package.as_ref().map(manifest_of) else { continue };
            let candidate = builder.read_candidate(read, test);
            if let Some(provider) = reader.as_ref().filter(|provider| **provider != owner && read.role == ReadRole::ShippedEmbed)
                && candidate.placed()
            {
                consumers.entry(owner.clone()).or_default().change(provider, Change::Read(at)).selected = true;
            }
            builder.add(input_key(&full, owner), candidate);
        }
        let Some(reader) = reader else { continue };
        if read.role == ReadRole::ShippedEmbed {
            for (owner, dependent) in elsewhere(&read.dependents, &reader) {
                let witness = builder.use_witness(read_kind(read), builder.read_steps(read), dependent);
                consumers.entry(owner).or_default().uses(&reader, Change::Read(at), dependent.proof, witness);
            }
        }
        if !full.contains(&reader) && read.role != ReadRole::TestRead {
            continue;
        }
        let key = input_key(&full, reader);
        for lead in &read.binary_leads {
            let candidate = builder.lead_candidate(read, lead);
            builder.add(key.clone(), candidate);
        }
        if read.tests.is_empty() && read.binary_leads.is_empty() && key.1 == RunKind::ChangedInput {
            builder.entries.entry(key).or_default();
        }
    }

    let mut brackets = Vec::new();
    for ((bracket, run, manifest), candidates) in std::mem::take(&mut builder.entries) {
        let Some(owner) = packages.owner(&manifest) else { continue };
        let candidates: Vec<TestCandidate> = candidates.into_values().map(Merged::finish).collect();
        let (status, reason) = match run {
            RunKind::ChangedInput if !candidates.iter().any(trusted) => (RunStatus::NeedsReview, Some(EntryReason::NoTrustedSelector)),
            _ => (RunStatus::Proposed, None),
        };
        brackets.push(entry(bracket, run, status, owner, lookups, None, candidates, Vec::new(), reason));
    }

    for manifest in &full {
        let Some(owner) = packages.owner(manifest) else { continue };
        let seam = seams.get(manifest).map(|seam| seam.decision.clone());
        brackets.push(entry(Bracket::ChangedPackages, RunKind::FullPackage, RunStatus::Proposed, owner, lookups, seam, Vec::new(), Vec::new(), None));
    }
    let review: BTreeSet<String> = facts
        .build_inputs
        .iter()
        .flat_map(|input| &input.needs_review)
        .map(manifest_of)
        .filter(|manifest| !full.contains(manifest))
        .collect();
    for manifest in &review {
        let Some(owner) = packages.owner(manifest) else { continue };
        let reason = Some(EntryReason::EvidenceIncomplete);
        brackets.push(entry(Bracket::ChangedPackages, RunKind::FullPackage, RunStatus::NeedsReview, owner, lookups, None, Vec::new(), Vec::new(), reason));
    }

    for (manifest, consumer) in consumers {
        let Some(owner) = packages.owner(&manifest) else { continue };
        let with = |wanted: SeamState| consumer.providers.iter().filter(move |provider| state(provider) == Some(wanted));
        let changed = with(SeamState::Changed).next().is_some();
        let undetermined = with(SeamState::Undetermined).next().is_some();
        let unchanged = with(SeamState::Unchanged).next().is_some();
        let searched = !damaged(facts, &manifest)
            && !unsearched(facts, owner)
            && with(SeamState::Changed)
                .all(|provider| seams.get(provider).is_some_and(Seam::searchable) && !damaged(facts, provider) && !embeds_unsearched(facts, provider));

        // Of the changed interfaces: a runnable test was selected here, a use
        // is proven, or a use is at least spelled.
        let (mut selected, mut proven, mut spelled) = (false, false, false);
        let mut candidates = BTreeMap::new();
        let mut uses: BTreeSet<Witness> = BTreeSet::new();
        let mut leads: BTreeSet<Witness> = BTreeSet::new();
        for ((provider, change), reached) in consumer.reached {
            let certain = match state(&provider) {
                // Beside a proven trigger, a declaration not known to be
                // exported is still only a possible interface change.
                Some(SeamState::Changed) => match change {
                    Change::Seed(at) => packages.exports(&provider, &facts.seeds[at]),
                    Change::Export(_) | Change::Read(_) => true,
                },
                Some(SeamState::Undetermined) => false,
                _ => continue,
            };
            let placed = reached.candidates.values().any(Merged::placed);
            let proven_test = reached.candidates.values().any(|candidate| candidate.proof != Proof::NameOnly);
            for candidate in reached.candidates.into_values() {
                merge_into(&mut candidates, candidate);
            }
            selected |= certain && placed;
            if placed || reached.selected {
                continue;
            }
            if certain && (proven_test || !reached.uses.is_empty()) {
                proven = true;
            } else {
                spelled = true;
            }
            uses.extend(reached.uses);
            leads.extend(reached.leads);
        }
        let candidates: Vec<TestCandidate> = candidates.into_values().map(Merged::finish).collect();

        let (status, reason) = if full.contains(&manifest) {
            if !changed && !undetermined {
                continue;
            }
            (RunStatus::Skipped, Some(EntryReason::CoveredByFullRun))
        } else if selected {
            (RunStatus::Proposed, None)
        } else if proven {
            (RunStatus::NeedsReview, Some(EntryReason::NoTrustedSelector))
        } else if spelled || undetermined || changed && !searched {
            (RunStatus::NeedsReview, Some(EntryReason::EvidenceIncomplete))
        } else if changed {
            // The search was complete, and nothing here uses the changed
            // interface outside the tests a changed-input run selects.
            continue;
        } else if unchanged {
            (RunStatus::Skipped, Some(EntryReason::SeamUnchanged))
        } else {
            continue;
        };
        let shown = match reason {
            Some(EntryReason::CoveredByFullRun) => BTreeSet::new(),
            Some(EntryReason::EvidenceIncomplete) => uses.into_iter().chain(leads).collect(),
            _ => uses,
        };
        let uses = shown
            .into_iter()
            .filter(|witness| !candidates.iter().flat_map(|candidate| &candidate.evidence).any(|evidence| evidence.steps.starts_with(&witness.steps)))
            .collect();
        brackets.push(entry(Bracket::Dependents, RunKind::Narrowed, status, owner, lookups, None, candidates, uses, reason));
    }

    Assembled { changes, brackets, coverage: coverage.into_iter().collect() }
}

#[allow(clippy::too_many_arguments)]
fn entry(
    bracket: Bracket,
    run: RunKind,
    status: RunStatus,
    owner: &PackageOwner,
    lookups: &Lookups<'_>,
    seam: Option<SeamDecision>,
    candidates: Vec<TestCandidate>,
    uses: Vec<Witness>,
    reason: Option<EntryReason>,
) -> BracketEntry {
    BracketEntry {
        bracket,
        run,
        status,
        package: package_ref(owner),
        launch_directory: (lookups.launch)(owner),
        seam,
        candidates,
        uses,
        reason,
    }
}

/// The entry a test that reads a changed path, or a whole-binary lead, of
/// the package at `manifest` belongs to.
fn input_key(full: &BTreeSet<String>, manifest: String) -> EntryKey {
    if full.contains(&manifest) {
        (Bracket::ChangedSymbols, RunKind::Narrowed, manifest)
    } else {
        (Bracket::ChangedPackages, RunKind::ChangedInput, manifest)
    }
}

/// `dependents` in another package than `provider`, each with its manifest.
fn elsewhere<'d>(dependents: &'d [PackageDependent], provider: &str) -> impl Iterator<Item = (String, &'d PackageDependent)> {
    dependents.iter().filter_map(move |dependent| {
        let owner = manifest_of(dependent.package.as_ref()?);
        (owner != provider).then_some((owner, dependent))
    })
}

// Why finding no use of a changed interface may not mean there is none. A
// dependency declaration that proves no edge and the depth bound are not
// reasons: registry dependencies alone would leave every package for review.

/// Whether the reference search of `consumer`'s own files was incomplete.
fn unsearched(facts: &RepositoryFacts, consumer: &PackageOwner) -> bool {
    facts.coverage.iter().any(|entry| {
        entry.stage == CoverageStage::References
            && entry.status != ThStatus::Searched
            && entry.reason != Some(ThReason::DepthTruncated)
            && matches!(&entry.scope, ThScope::Package { dir } if *dir == consumer.dir)
    })
}

/// Whether the cross-package search had no complete view of the package at
/// `manifest`, which the coverage detail names.
fn damaged(facts: &RepositoryFacts, manifest: &str) -> bool {
    facts.coverage.iter().any(|entry| {
        entry.stage == CoverageStage::Dependents
            && matches!(entry.reason, Some(ThReason::IncompleteSources | ThReason::ProviderNotCaptured))
            && entry.detail.as_deref() == Some(manifest)
    })
}

/// Whether the package at `manifest` ships an embed of a changed file whose
/// users could not all be looked for. That includes one whose declaration is
/// gone: an unchanged public function may have passed its text on.
fn embeds_unsearched(facts: &RepositoryFacts, manifest: &str) -> bool {
    facts.reads.iter().any(|read| {
        read.role == ReadRole::ShippedEmbed
            && (!read.followed || read.callers_uncertain)
            && read.package.as_ref().is_some_and(|reader| manifest_of(reader) == manifest)
    })
}

/// A candidate whose selector can run as it stands.
fn trusted(candidate: &TestCandidate) -> bool {
    matches!(candidate.selector, Selector::Nextest(_))
}

/// The packages the facts name, by manifest, and each directory's manifest.
struct Packages<'f> {
    by_manifest: BTreeMap<String, &'f PackageOwner>,
    by_dir: HashMap<&'f str, String>,
    evidence: BTreeMap<String, &'f PackageEvidence>,
    /// Per package, [`interface_declarations`].
    interface: BTreeMap<String, BTreeSet<(String, &'f str)>>,
}

impl<'f> Packages<'f> {
    fn new(facts: &'f RepositoryFacts) -> Self {
        let mut owners: Vec<&'f PackageOwner> = Vec::new();
        for row in &facts.changes {
            owners.extend([&row.base, &row.current].into_iter().flatten().filter_map(|side| side.owner.as_ref()));
        }
        for package in &facts.packages {
            owners.push(&package.owner);
            owners.extend(&package.dependents);
            for export in &package.exports {
                owners.extend(export.tests.iter().filter_map(|test| test.package.as_ref()));
                owners.extend(export.dependents.iter().filter_map(|dependent| dependent.package.as_ref()));
            }
        }
        for input in &facts.build_inputs {
            owners.extend(input.affected.iter().chain(&input.needs_review));
        }
        for seed in &facts.seeds {
            owners.push(&seed.package);
            owners.extend(seed.tests.iter().filter_map(|test| test.package.as_ref()));
            owners.extend(seed.dependents.iter().filter_map(|dependent| dependent.package.as_ref()));
        }
        for read in &facts.reads {
            owners.extend(read.package.as_ref());
            owners.extend(read.tests.iter().filter_map(|test| test.package.as_ref()));
            owners.extend(read.dependents.iter().filter_map(|dependent| dependent.package.as_ref()));
        }
        let mut by_manifest = BTreeMap::new();
        let mut by_dir = HashMap::new();
        for owner in owners {
            by_dir.entry(owner.dir.as_str()).or_insert_with(|| manifest_of(owner));
            by_manifest.entry(manifest_of(owner)).or_insert(owner);
        }
        let evidence = facts.packages.iter().map(|package| (manifest_of(&package.owner), package)).collect();
        let interface = facts.packages.iter().map(|package| (manifest_of(&package.owner), interface_declarations(package))).collect();
        Self { by_manifest, by_dir, evidence, interface }
    }

    fn owner(&self, manifest: &str) -> Option<&'f PackageOwner> {
        self.by_manifest.get(manifest).copied()
    }

    /// Whether `seed` is known to belong to the interface of its package, at
    /// `provider`.
    fn exports(&self, provider: &str, seed: &SeedEvidence) -> bool {
        self.interface.get(provider).is_some_and(|names| names.contains(&(text_of(&seed.path), seed.qualified_name.as_str())))
    }

    /// The manifest of the package at `dir`; the directory itself when the
    /// facts name no package there.
    fn manifest_at(&self, dir: &str) -> String {
        self.by_dir.get(dir).cloned().unwrap_or_else(|| dir.to_owned())
    }
}

/// A package's identity: its manifest, or its directory when its ecosystem
/// names no single manifest file.
fn manifest_of(owner: &PackageOwner) -> String {
    owner.manifest.clone().unwrap_or_else(|| owner.dir.clone())
}

fn package_ref(owner: &PackageOwner) -> PackageRef {
    PackageRef { manifest: manifest_of(owner), name: owner.name.clone(), area: owner.area.clone() }
}

fn is_cargo(owner: &PackageOwner) -> bool {
    owner.manifest.as_deref().is_some_and(|manifest| manifest == "Cargo.toml" || manifest.ends_with("/Cargo.toml"))
}

/// The path as the report spells it: UTF-8 with `/`, or Git's escaped
/// form for a name that is not UTF-8.
fn text_of(path: &GitPath) -> String {
    match std::str::from_utf8(path.as_bytes()) {
        Ok(text) => text.to_owned(),
        Err(_) => path.escaped(),
    }
}

/// `path` relative to the package directory `dir`, when it is below it.
fn below<'p>(path: &'p str, dir: &str) -> Option<&'p str> {
    if dir.is_empty() {
        return Some(path);
    }
    path.strip_prefix(dir)?.strip_prefix('/')
}

/// The packages bracket 2 runs in full: every changed Cargo package (an
/// owned file changed on either side), every member a build input is
/// attributed to, and every package whose shipped code embeds, or may embed,
/// a changed path.
fn full_run_set(facts: &RepositoryFacts, packages: &Packages<'_>) -> BTreeSet<String> {
    let mut full: BTreeSet<String> = facts
        .packages
        .iter()
        .filter(|package| package.changed && is_cargo(&package.owner))
        .map(|package| manifest_of(&package.owner))
        .collect();
    full.extend(facts.build_inputs.iter().flat_map(|input| &input.affected).filter(|owner| is_cargo(owner)).map(manifest_of));
    full.extend(
        facts
            .reads
            .iter()
            .filter(|read| read.role == ReadRole::ShippedEmbed || read.may_ship)
            .filter_map(|read| read.package.as_ref())
            .filter(|owner| is_cargo(owner))
            .map(manifest_of),
    );
    full.retain(|manifest| packages.owner(manifest).is_some());
    full
}

/// A package's seam decision, and whether the inspection behind it could
/// have missed a trigger. A `changed` decision can be incomplete too.
struct Seam {
    decision: SeamDecision,
    incomplete: bool,
}

impl Seam {
    /// Whether searching for the uses of what the triggers name covers every
    /// change of the interface. An integration test or golden file names
    /// nothing to search for.
    fn searchable(&self) -> bool {
        !self.incomplete
            && self
                .decision
                .triggers
                .iter()
                .all(|trigger| !matches!(trigger.kind, SeamTriggerKind::IntegrationTest | SeamTriggerKind::GoldenInput))
    }
}

/// The shared-interface decision of the package at `manifest`.
fn seam(manifest: &str, facts: &RepositoryFacts, packages: &Packages<'_>) -> Seam {
    let Some(owner) = packages.owner(manifest) else {
        return Seam { decision: SeamDecision { state: SeamState::Undetermined, triggers: Vec::new() }, incomplete: true };
    };
    let evidence = packages.evidence.get(manifest);
    let mut triggers = BTreeSet::new();

    for export in evidence.map(|package| package.exports.as_slice()).unwrap_or_default() {
        let kind = match export.kind {
            ExportChangeKind::AliasAdded | ExportChangeKind::AliasRemoved | ExportChangeKind::AliasRedirected => {
                SeamTriggerKind::PublicReexport
            }
            _ => SeamTriggerKind::ExportedDeclaration,
        };
        let declared = [&export.current, &export.base].into_iter().flatten().find_map(|binding| match binding {
            ExportBinding::Declaration { path, .. } => Some(text_of(path)),
            _ => None,
        });
        triggers.insert(SeamTrigger {
            kind,
            path: declared.unwrap_or_else(|| manifest.to_owned()),
            declaration: Some(export.path.clone()),
        });
    }

    let owns = |side: &Option<tree_hugger::blast_radius::LedgerSide>| {
        side.as_ref().and_then(|side| side.owner.as_ref()).is_some_and(|side_owner| manifest_of(side_owner) == manifest)
    };
    let mut incomplete = evidence.is_some_and(|package| !package.export_limits.is_empty());
    for row in &facts.changes {
        if !owns(&row.current) && !owns(&row.base) {
            continue;
        }
        if matches!(
            row.analysis,
            FileAnalysisStatus::ParseFailed | FileAnalysisStatus::Unreadable | FileAnalysisStatus::GrammarUnavailable
        ) {
            incomplete = true;
        }
        if row.kind == LedgerChangeKind::Added {
            continue;
        }
        let edited = row.kind != LedgerChangeKind::Modified || row.declarations.iter().any(|change| change.kind != ChangeKind::Added);
        // A file moved away from a tests or golden directory is gone from it.
        let found = [&row.current, &row.base].into_iter().filter(|side| owns(side)).flatten().find_map(|side| {
            let path = text_of(&side.path);
            let relative = below(&path, &owner.dir)?;
            let kind = if GOLDEN_DIRS.iter().any(|dir| relative.starts_with(dir)) {
                SeamTriggerKind::GoldenInput
            } else if edited && relative.starts_with("tests/") && relative.ends_with(".rs") {
                SeamTriggerKind::IntegrationTest
            } else {
                return None;
            };
            Some(SeamTrigger { kind, path, declaration: None })
        });
        triggers.extend(found);
    }

    for read in &facts.reads {
        if read.package.as_ref().is_none_or(|reader| manifest_of(reader) != manifest) {
            continue;
        }
        incomplete |= read.may_ship;
        let path = text_of(&read.path);
        if read.role == ReadRole::ShippedEmbed {
            triggers.insert(SeamTrigger { kind: SeamTriggerKind::ShippedEmbed, path, declaration: None });
        } else if read.role == ReadRole::TestRead
            && read.change != LedgerChangeKind::Added
            && below(&path, &owner.dir).is_some_and(|relative| GOLDEN_DIRS.iter().any(|dir| relative.starts_with(dir)))
        {
            triggers.insert(SeamTrigger { kind: SeamTriggerKind::GoldenInput, path, declaration: None });
        }
    }

    // A source nobody could read may embed the changed file.
    incomplete |= facts.coverage.iter().any(|entry| {
        entry.status != ThStatus::Searched
            && (entry.stage == CoverageStage::Declarations || matches!(entry.reason, Some(ThReason::ReadFailed | ThReason::ReadDenied)))
            && entry.scope == ThScope::Package { dir: owner.dir.clone() }
    });
    let state = if !triggers.is_empty() {
        SeamState::Changed
    } else if incomplete {
        SeamState::Undetermined
    } else {
        SeamState::Unchanged
    };
    Seam { decision: SeamDecision { state, triggers: triggers.into_iter().collect() }, incomplete }
}

/// One change to a provider's interface: an index into the facts' seeds or
/// reads, or into the provider's exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Change {
    Seed(usize),
    Export(usize),
    Read(usize),
}

/// What one change reaches in one consumer package.
#[derive(Default)]
struct Reached {
    candidates: BTreeMap<(Selector, SourceLocation), Merged>,
    /// A changed-input or bracket 1 entry of the consumer already selects a
    /// runnable test for this change.
    selected: bool,
    uses: BTreeSet<Witness>,
    /// Uses by name only.
    leads: BTreeSet<Witness>,
}

/// One package's dependence on the changed ones: every provider it depends
/// on, and what each change to a provider's interface reaches in it.
#[derive(Default)]
struct Consumer {
    providers: BTreeSet<String>,
    reached: BTreeMap<(String, Change), Reached>,
}

impl Consumer {
    fn change(&mut self, provider: &str, change: Change) -> &mut Reached {
        self.providers.insert(provider.to_owned());
        self.reached.entry((provider.to_owned(), change)).or_default()
    }

    fn test(&mut self, provider: &str, change: Change, candidate: Merged) {
        merge_into(&mut self.change(provider, change).candidates, candidate);
    }

    fn uses(&mut self, provider: &str, change: Change, proof: ThProof, witness: Witness) {
        let reached = self.change(provider, change);
        if proof == ThProof::NameOnly { &mut reached.leads } else { &mut reached.uses }.insert(witness);
    }
}

type EntryKey = (Bracket, RunKind, String);

struct Builder<'b, 'f> {
    texts: &'b Texts<'f>,
    coverage: &'b mut BTreeSet<CoverageRecord>,
    entries: BTreeMap<EntryKey, BTreeMap<(Selector, SourceLocation), Merged>>,
}

impl Builder<'_, '_> {
    fn add(&mut self, key: EntryKey, candidate: Merged) {
        merge_into(self.entries.entry(key).or_default(), candidate);
    }

    /// A test reached from a changed declaration.
    fn seed_candidate(&mut self, test: &WitnessedTest) -> Merged {
        let kind = match test.kind {
            ThWitnessKind::ChangedTest => WitnessKind::ChangedTest,
            ThWitnessKind::InputRead => WitnessKind::FileRead,
            _ => WitnessKind::Reference,
        };
        let steps = test.witness.iter().map(|step| self.step(step)).collect();
        let source = self.location(&test.path, Some(&test.span));
        Merged::new(Some(test.distance), proof(test.proof), self.selector(&test.placement, &source), source, Witness { kind, steps })
    }

    /// A test reached because it reads a changed path (through `read`).
    fn read_candidate(&mut self, read: &ReadEvidence, test: &WitnessedTest) -> Merged {
        let mut steps = self.read_steps(read);
        steps.extend(test.witness.iter().map(|step| self.step(step)));
        let source = self.location(&test.path, Some(&test.span));
        let selector = self.selector(&test.placement, &source);
        Merged::new(None, Proof::FileRead, selector, source, Witness { kind: read_kind(read), steps })
    }

    /// A whole test binary proposed for a read no test in it narrows.
    fn lead_candidate(&mut self, read: &ReadEvidence, lead: &BinaryLead) -> Merged {
        let selector = Selector::Nextest(NextestSelector {
            package: Some(lead.package.clone()),
            target_kind: Some(lead.kind.as_str().to_owned()),
            target_name: lead.target.clone(),
            test_name: None,
            name_match: Some(NameMatch::WholeBinary),
            filter: Some(lead.filter.clone()),
        });
        let source = self.location(&read.reader, Some(&read.span));
        Merged::new(None, Proof::FileRead, selector, source, Witness { kind: read_kind(read), steps: self.read_steps(read) })
    }

    /// From the changed path to the read site: the transclusion chain
    /// (innermost document first), then the reading declaration.
    fn read_steps(&self, read: &ReadEvidence) -> Vec<WitnessStep> {
        let mut steps: Vec<WitnessStep> = read
            .through
            .iter()
            .rev()
            .map(|document| WitnessStep { location: SourceLocation { path: text_of(document), range: None }, owner: None, dangling: false })
            .collect();
        steps.push(WitnessStep {
            location: self.location(&read.reader, Some(&read.span)),
            owner: read.owner.as_ref().map(|owner| owner.qualified_name.clone()),
            dangling: false,
        });
        steps
    }

    /// `dependent`'s first use, after `steps` and whatever leads from the
    /// change to the item it uses.
    fn use_witness(&self, kind: WitnessKind, mut steps: Vec<WitnessStep>, dependent: &PackageDependent) -> Witness {
        steps.extend(dependent.witness.iter().chain(dependent.sites.first()).map(|step| self.step(step)));
        Witness { kind, steps }
    }

    fn step(&self, step: &ThStep) -> WitnessStep {
        WitnessStep {
            location: self.location(&step.path, Some(&step.site.span)),
            owner: step.owner.as_ref().map(|owner| owner.qualified_name.clone()),
            dangling: step.dangling,
        }
    }

    fn location(&self, path: &GitPath, span: Option<&TextSpan>) -> SourceLocation {
        let range = span.and_then(|span| self.texts.current(path).map(|bytes| source_range(span, &bytes)));
        SourceLocation { path: text_of(path), range }
    }

    /// The runner selector of `placement`; an unplaced test also adds an
    /// `unplaced_selector` coverage record for its source.
    fn selector(&mut self, placement: &TestPlacement, source: &SourceLocation) -> Selector {
        match placement {
            TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => Selector::Nextest(nextest_selector(nextest)),
            TestPlacement::Unplaced { reason, nextest } => {
                self.coverage.insert(CoverageRecord {
                    stage: Stage::References,
                    scope: CoverageScope::Path { path: source.path.clone() },
                    status: CoverageStatus::Limited,
                    reason: Some(CoverageReason::UnplacedSelector),
                });
                Selector::Unplaced { reason: unplaced_reason(*reason), nextest: nextest.as_ref().map(nextest_selector) }
            }
        }
    }
}

fn read_kind(read: &ReadEvidence) -> WitnessKind {
    if read.through.is_empty() { WitnessKind::FileRead } else { WitnessKind::Transclusion }
}

/// One candidate while its evidence is merged: the nearest numbered
/// distance, the strongest proof at it, and one shortest witness per kind.
struct Merged {
    distance: Option<usize>,
    proof: Proof,
    selector: Selector,
    source: SourceLocation,
    evidence: BTreeMap<WitnessKind, Witness>,
}

impl Merged {
    fn new(distance: Option<usize>, proof: Proof, selector: Selector, source: SourceLocation, witness: Witness) -> Self {
        Self { distance, proof, selector, source, evidence: BTreeMap::from([(witness.kind, witness)]) }
    }

    fn placed(&self) -> bool {
        matches!(self.selector, Selector::Nextest(_))
    }

    fn absorb(&mut self, other: Merged) {
        match (self.distance, other.distance) {
            (Some(mine), Some(theirs)) if theirs < mine => (self.distance, self.proof) = (other.distance, other.proof),
            (Some(mine), Some(theirs)) if theirs == mine => self.proof = self.proof.min(other.proof),
            (None, Some(_)) => (self.distance, self.proof) = (other.distance, other.proof),
            _ => {}
        }
        for (kind, witness) in other.evidence {
            match self.evidence.get(&kind) {
                Some(known) if (known.steps.len(), known) <= (witness.steps.len(), &witness) => {}
                _ => {
                    self.evidence.insert(kind, witness);
                }
            }
        }
    }

    fn finish(self) -> TestCandidate {
        TestCandidate {
            distance: self.distance,
            proof: self.proof,
            selector: self.selector,
            source: self.source,
            evidence: self.evidence.into_values().collect(),
        }
    }
}

fn merge_into(candidates: &mut BTreeMap<(Selector, SourceLocation), Merged>, candidate: Merged) {
    let key = (candidate.selector.clone(), candidate.source.clone());
    match candidates.get_mut(&key) {
        Some(known) => known.absorb(candidate),
        None => {
            candidates.insert(key, candidate);
        }
    }
}

fn proof(proof: ThProof) -> Proof {
    match proof {
        ThProof::ChangedTest => Proof::ChangedTest,
        ThProof::Established => Proof::Established,
        ThProof::Resolved => Proof::Resolved,
        ThProof::NameOnly => Proof::NameOnly,
    }
}

fn nextest_selector(nextest: &NextestPlacement) -> NextestSelector {
    let target = nextest.target.as_ref();
    NextestSelector {
        package: nextest.package.clone(),
        target_kind: target.map(|target| target.kind.as_str().to_owned()),
        target_name: target.and_then(|target| target.name.clone()),
        test_name: nextest.test_name.clone(),
        name_match: nextest.name_match.map(|name_match| match name_match {
            ThNameMatch::Exact => NameMatch::Exact,
            ThNameMatch::Prefix => NameMatch::Family,
        }),
        filter: nextest.filter.clone(),
    }
}

fn unplaced_reason(reason: ThUnplaced) -> UnplacedReason {
    match reason {
        ThUnplaced::AmbiguousModuleRoute | ThUnplaced::MissingPackageName => UnplacedReason::Ambiguous,
        ThUnplaced::UnsupportedHarness => UnplacedReason::CustomHarness,
        ThUnplaced::UnsupportedLanguage => UnplacedReason::UnsupportedLanguage,
        ThUnplaced::NoCargoPackage
        | ThUnplaced::NoCrateRoot
        | ThUnplaced::ConditionalModulePath
        | ThUnplaced::IncompleteModuleGraph
        | ThUnplaced::UnprovenModuleRoute
        | ThUnplaced::BuildScript => UnplacedReason::UnprovenTarget,
    }
}

fn coverage_record(entry: &CoverageEntry, packages: &Packages<'_>) -> CoverageRecord {
    let stage = match entry.stage {
        CoverageStage::Changes => Stage::Changes,
        CoverageStage::Declarations => Stage::Declarations,
        CoverageStage::References => Stage::References,
        CoverageStage::InputReads => Stage::InputReads,
        CoverageStage::Dependents => Stage::Dependents,
        _ => Stage::Documents,
    };
    let scope = match &entry.scope {
        ThScope::Package { dir } => CoverageScope::Package { manifest: packages.manifest_at(dir) },
        ThScope::Path { path } => CoverageScope::Path { path: text_of(path) },
        _ => CoverageScope::Repository,
    };
    let status = match entry.status {
        ThStatus::Searched => CoverageStatus::Searched,
        ThStatus::Skipped => CoverageStatus::Skipped,
        _ => CoverageStatus::Limited,
    };
    let reason = entry.reason.map(|reason| match reason {
        ThReason::ReadDenied => CoverageReason::ReadDenied,
        ThReason::ReadFailed => CoverageReason::ReadFailed,
        ThReason::ParseFailed => CoverageReason::ParseFailed,
        ThReason::GrammarUnavailable => CoverageReason::GrammarUnavailable,
        ThReason::ManifestInvalid => CoverageReason::ManifestInvalid,
        ThReason::DepthTruncated => CoverageReason::DepthTruncated,
        ThReason::ConfigLimited => CoverageReason::ConfigLimited,
        ThReason::DependencyEdgeLimited => CoverageReason::DependencyEdgeLimited,
        ThReason::IncompleteSources => CoverageReason::IncompleteSources,
        ThReason::ProviderNotCaptured => CoverageReason::ProviderNotCaptured,
        ThReason::UnsupportedPackage => CoverageReason::UnsupportedLanguage,
        ThReason::ExportsLimited => CoverageReason::ExportsLimited,
        // A reason a newer Tree Hugger adds is at least a limit on what
        // was read.
        _ => CoverageReason::ReadFailed,
    });
    CoverageRecord { stage, scope, status, reason }
}

/// The declarations, on either side, whose own change changed `package`'s
/// exported interface. An alias change is no change of what it names.
fn interface_declarations(package: &PackageEvidence) -> BTreeSet<(String, &str)> {
    package
        .exports
        .iter()
        .filter(|export| {
            !matches!(export.kind, ExportChangeKind::AliasAdded | ExportChangeKind::AliasRemoved | ExportChangeKind::AliasRedirected)
        })
        .flat_map(|export| [&export.current, &export.base])
        .flatten()
        .filter_map(|binding| match binding {
            ExportBinding::Declaration { path, qualified_name, .. } => Some((text_of(path), qualified_name.as_str())),
            _ => None,
        })
        .collect()
}

fn change_row(row: &LedgerRow, facts: &RepositoryFacts, texts: &Texts<'_>) -> ChangeRow {
    let status = match row.kind {
        LedgerChangeKind::Added => FileChangeStatus::Added,
        LedgerChangeKind::Deleted => FileChangeStatus::Deleted,
        LedgerChangeKind::MovedExact | LedgerChangeKind::MovedEdited => FileChangeStatus::Moved,
        _ => FileChangeStatus::Modified,
    };
    let analysis = match row.analysis {
        FileAnalysisStatus::Compared => FileAnalysis::Compared,
        FileAnalysisStatus::NotSource => FileAnalysis::NotSource,
        FileAnalysisStatus::GrammarUnavailable => FileAnalysis::GrammarUnavailable,
        FileAnalysisStatus::ParseFailed => FileAnalysis::ParseFailed,
        _ => FileAnalysis::Unreadable,
    };
    let side = |side: &Option<tree_hugger::blast_radius::LedgerSide>| {
        side.as_ref().map(|side| ChangeSide { path: text_of(&side.path), owner: side.owner.as_ref().map(package_ref) })
    };
    let current_bytes = row.current.as_ref().and_then(|side| texts.current(&side.path));
    let base_bytes = row.base.as_ref().and_then(|side| facts.base_blobs.get(&side.path));
    let owner_manifest = row
        .current
        .as_ref()
        .or(row.base.as_ref())
        .and_then(|side| side.owner.as_ref())
        .map(manifest_of);
    let export_changes = owner_manifest
        .and_then(|manifest| facts.packages.iter().find(|package| manifest_of(&package.owner) == manifest))
        .map(interface_declarations)
        .unwrap_or_default();
    let declarations = row
        .declarations
        .iter()
        .map(|change| {
            let visibility = change.record.as_ref().map(|record| &record.visibility);
            let exported = visibility.is_some_and(|visibility| visibility.is_exported);
            let test = visibility.is_some_and(|visibility| visibility.is_test);
            let shape_changed = change.kind != ChangeKind::Modified || change.classes.contains(&ThClass::Signature);
            let in_delta = [&row.current, &row.base]
                .into_iter()
                .flatten()
                .any(|side| export_changes.contains(&(text_of(&side.path), change.qualified_name.as_str())));
            DeclarationChange {
                qualified_name: change.qualified_name.clone(),
                kind: kind_token(change.symbol_kind).to_owned(),
                change: match change.kind {
                    ChangeKind::Added => DeclarationChangeKind::Added,
                    ChangeKind::Removed => DeclarationChangeKind::Removed,
                    ChangeKind::Modified => DeclarationChangeKind::Modified,
                },
                classes: change.classes.iter().map(|class| change_class(*class)).collect(),
                exported,
                test,
                interface_changed: !test && (in_delta || exported && shape_changed),
                current: change.current.as_ref().zip(current_bytes.as_deref()).map(|(side, bytes)| source_range(&side.span, bytes)),
                base: change.base.as_ref().zip(base_bytes).map(|(side, bytes)| source_range(&side.span, bytes)),
            }
        })
        .collect();
    ChangeRow {
        status,
        current: side(&row.current),
        base: side(&row.base),
        language: row.language.map(|language| language.query_name().to_owned()),
        analysis,
        declarations,
    }
}

fn change_class(class: ThClass) -> ChangeClass {
    match class {
        ThClass::Signature => ChangeClass::Signature,
        ThClass::Body => ChangeClass::Body,
        ThClass::Docs => ChangeClass::Docs,
        ThClass::Formatting => ChangeClass::Formatting,
    }
}

/// Tree Hugger's declaration kind as a snake_case token.
fn kind_token(kind: SymbolKindV2) -> &'static str {
    match kind {
        SymbolKindV2::Function => "function",
        SymbolKindV2::Method => "method",
        SymbolKindV2::Constructor => "constructor",
        SymbolKindV2::Type => "type",
        SymbolKindV2::Class => "class",
        SymbolKindV2::Interface => "interface",
        SymbolKindV2::Enum => "enum",
        SymbolKindV2::Trait => "trait",
        SymbolKindV2::Module => "module",
        SymbolKindV2::Namespace => "namespace",
        SymbolKindV2::Field => "field",
        SymbolKindV2::Property => "property",
        SymbolKindV2::Variable => "variable",
        SymbolKindV2::Constant => "constant",
        SymbolKindV2::Parameter => "parameter",
        SymbolKindV2::TypeAlias => "type_alias",
        SymbolKindV2::EnumVariant => "enum_variant",
        SymbolKindV2::Macro => "macro",
        SymbolKindV2::Unknown => "unknown",
    }
}

/// `span` with its columns counted in characters of `bytes`. Tree Hugger's
/// columns are one-based byte columns.
fn source_range(span: &TextSpan, bytes: &[u8]) -> SourceRange {
    let column = |offset: u32, byte_column: u32| {
        let offset = (offset as usize).min(bytes.len());
        let start = offset.saturating_sub(byte_column.saturating_sub(1) as usize);
        String::from_utf8_lossy(&bytes[start..offset]).chars().count() + 1
    };
    SourceRange {
        line: span.start.line.max(1) as usize,
        column: column(span.start_byte, span.start.column),
        end_line: span.end.line.max(1) as usize,
        end_column: column(span.end_byte, span.end.column),
    }
}

/// Current file bytes: the facts' captured read, else one lookup per path.
struct Texts<'f> {
    facts: &'f RepositoryFacts,
    read: &'f dyn Fn(&GitPath) -> Option<Vec<u8>>,
    memo: RefCell<HashMap<GitPath, Option<Rc<[u8]>>>>,
}

impl Texts<'_> {
    fn current(&self, path: &GitPath) -> Option<Rc<[u8]>> {
        let mut memo = self.memo.borrow_mut();
        let bytes = memo.entry(path.clone()).or_insert_with(|| {
            if self.facts.current_reads.contains_key(path) {
                // A changed path that is gone or unreadable is not read again.
                return self.facts.current_bytes(path).map(Rc::from);
            }
            (self.read)(path).map(Rc::from)
        });
        bytes.clone()
    }
}
