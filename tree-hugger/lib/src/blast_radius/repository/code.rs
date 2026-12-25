//! The code evidence stage of [`repository_facts`](super::repository_facts):
//! Rust package inventories captured once on each side, the Cargo edge
//! maps, export deltas, the test walk from every changed declaration and
//! every reader of a changed path, and the coverage of each.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use sniff::filesystem::repo::{PackageEcosystem, RepoInfo};

use super::modules::ModuleRoutes;
use super::{
    BuildInputChange, BuildInputKind, CoverageEntry, CoverageReason, CoverageScope, CoverageStage, CoverageStatus,
    CurrentRead, LedgerChangeKind, LedgerRow, Owners, PackageOwner, Transclusion, area_of, base_path, catalog_owner,
};
use crate::blast_radius::witnesses::{
    BinaryLead, ExportBinding, ExportChange, ExportChangeKind, PackageCrossing, PackageDependent, PackageEvidence, Proof,
    ReadEvidence, ReadSide, SearchGaps, SeedEvidence, WitnessKind, WitnessStep, WitnessedTest,
};
use crate::blast_radius::{RunnerPlacement, TestPlacement, TestSelection};
use crate::change::{CachePolicy, ChangeClass, ChangeKind, ChangeSide, SymbolChange};
use crate::package::capture::{BaseTree, LocalProbe, LocalReadObserver, LocalReadOutcome};
use crate::package::checkout::{CommittedEntry, GitPath};
use crate::package::manifest::{CargoDependency, CargoDependencySource, CargoManifest, CargoTargetKind, load_cargo_manifest};
use crate::package::references::evidence::{self, EvidenceWalk, FoundTest, Origin, Records, RootFound, Step, WalkSide};
use crate::package::references::input_reads::{InputRead, ReadRole, package_input_reads};
use crate::package::references::inventory::{CapturedSource, PackageInventory, PackageScope, ScopeKind};
use crate::package::references::rust::dependencies::{
    DependencyEdges, EdgeLimitKind, ManifestEntry, dependency_edges, inventory_edges,
};
use crate::package::references::rust::exports::{ExportEntry, ExportView, ExportedTarget, export_view};
use crate::package::references::rust::placement::nextest_binary_filter;
use crate::package::references::rust::reads::may_read;
use crate::package::references::rust::workspace::CrossLimit;
use crate::package::references::{ReferenceSeed, Tier};
use crate::shared::{ProgrammingLanguage, SymbolKindV2, SymbolScope};

/// What the code stage reads from the earlier stages.
pub(super) struct CodeRequest<'r, 'a> {
    pub root: &'r Path,
    pub depth: usize,
    pub cache: CachePolicy<'a>,
    pub catalog: &'r RepoInfo,
    pub observer: &'r dyn LocalReadObserver,
    pub rows: &'r [LedgerRow],
    pub transclusions: &'r [Transclusion],
    pub current_reads: &'r BTreeMap<GitPath, CurrentRead>,
    pub base_blobs: &'r BTreeMap<GitPath, Vec<u8>>,
    pub base_tree: Option<&'r BaseTree>,
}

/// What the code stage adds to the facts.
#[derive(Debug, Default)]
pub(super) struct CodeEvidence {
    pub packages: Vec<PackageEvidence>,
    pub seeds: Vec<SeedEvidence>,
    pub reads: Vec<ReadEvidence>,
    pub modules: ModuleRoutes,
}

/// One side's captured Rust packages.
#[derive(Default)]
struct SideInventories {
    /// By manifest path (checkout-joined).
    inventories: BTreeMap<PathBuf, PackageInventory>,
    owners: BTreeMap<PathBuf, PackageOwner>,
}

pub(super) fn code_evidence(
    request: &CodeRequest<'_, '_>,
    owners: &mut Owners<'_>,
    build_inputs: &mut [BuildInputChange],
    coverage: &mut BTreeSet<CoverageEntry>,
) -> CodeEvidence {
    let root = request.root;
    let mut stage = Stage { root, coverage };

    // Current packages: every Cargo member of the catalog, read once,
    // taking the ledger's captured bytes.
    let mut current = SideInventories::default();
    let members: Vec<PackageOwner> = request
        .catalog
        .packages
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter(|package| package.ecosystem == PackageEcosystem::Cargo && !package.is_excluded)
        .map(catalog_owner)
        .collect();
    let captured = current_captures(root, request.current_reads);
    for owner in &members {
        let manifest = manifest_path(root, &owner.dir);
        let scope = package_scope(root, owner, &manifest);
        let reused: HashMap<PathBuf, CapturedSource> =
            captured.iter().filter(|(path, _)| path.starts_with(&scope.root)).map(|(path, read)| (path.clone(), read.clone())).collect();
        match PackageInventory::capture_observed(scope, reused, request.observer) {
            Ok(inventory) => {
                stage.inaccessible(&owner.dir, &inventory);
                current.owners.insert(manifest.clone(), owner.clone());
                current.inventories.insert(manifest, inventory);
            }
            Err(error) => stage.skipped(CoverageStage::References, &owner.dir, CoverageReason::ReadFailed, error.to_string()),
        }
    }
    // Only edges between captured members need the workspace manifest.
    let workspace = (!members.is_empty())
        .then(|| read_current(root, "Cargo.toml", request.current_reads, request.observer))
        .flatten()
        .filter(|bytes| load_cargo_manifest(&root.join("Cargo.toml"), bytes).is_ok_and(|manifest| manifest.workspace));
    let workspace_path = root.join("Cargo.toml");
    let current_list: Vec<&PackageInventory> = current.inventories.values().collect();
    let current_edges = inventory_edges(root, workspace.as_deref().map(|bytes| (workspace_path.as_path(), bytes)), &current_list);

    // Base manifests of every package either side knows, for the base
    // edges, without capturing their sources.
    let mut base_dirs: BTreeSet<String> = members.iter().map(|owner| owner.dir.clone()).collect();
    for row in request.rows {
        if let Some(owner) = row.base.as_ref().and_then(|side| owners.base_owner(&side.path)) {
            base_dirs.insert(owner.dir);
        }
    }
    let base_manifests: BTreeMap<String, CargoManifest> = request
        .base_tree
        .map(|tree| {
            base_dirs
                .iter()
                .filter_map(|dir| {
                    let bytes = base_bytes(tree, request.base_blobs, &join_git(dir, "Cargo.toml"))?;
                    let manifest = load_cargo_manifest(&manifest_path(root, dir), &bytes).ok()?;
                    Some((dir.clone(), manifest))
                })
                .collect()
        })
        .unwrap_or_default();
    let base_workspace = request.base_tree.and_then(|tree| base_bytes(tree, request.base_blobs, &join_git("", "Cargo.toml")));
    let base_workspace = base_workspace.and_then(|bytes| load_cargo_manifest(&workspace_path, &bytes).ok()).filter(|manifest| manifest.workspace);
    let base_paths: BTreeMap<String, PathBuf> = base_manifests.keys().map(|dir| (dir.clone(), manifest_path(root, dir))).collect();
    let base_entries: Vec<ManifestEntry<'_>> = base_manifests
        .iter()
        .filter(|(_, manifest)| manifest.package.is_some())
        .map(|(dir, manifest)| ManifestEntry { path: &base_paths[dir], manifest })
        .collect();
    let base_edges = match request.base_tree {
        Some(_) => dependency_edges(root, base_workspace.as_ref().map(|manifest| ManifestEntry { path: &workspace_path, manifest }), &base_entries),
        None => DependencyEdges::default(),
    };

    // Changed Rust packages, by manifest.
    let mut changed: BTreeSet<PathBuf> = BTreeSet::new();
    let mut base_owner_of: BTreeMap<PathBuf, PackageOwner> = BTreeMap::new();
    for row in request.rows {
        for (side, is_base) in [(&row.current, false), (&row.base, true)] {
            let Some(owner) = side.as_ref().and_then(|side| side.owner.clone()) else { continue };
            let Some(manifest) = owner.manifest.as_deref().filter(|manifest| manifest.ends_with("Cargo.toml")) else {
                if row.language.is_some() {
                    stage.skipped(CoverageStage::References, &owner.dir, CoverageReason::UnsupportedPackage, String::new());
                }
                continue;
            };
            let manifest = root.join(manifest);
            if is_base {
                base_owner_of.insert(manifest.clone(), owner);
            }
            changed.insert(manifest);
        }
    }

    // Seeds: every searchable changed declaration of a Rust package.
    let mut seeds: Vec<SeedEvidence> = Vec::new();
    let mut origins: Vec<Origin> = Vec::new();
    for row in request.rows {
        let Some(language) = row.language else { continue };
        for change in &row.declarations {
            if change.scope == crate::shared::SymbolScope::Local || change.classes == [ChangeClass::Formatting] {
                continue;
            }
            let removed = change.kind == ChangeKind::Removed;
            let side = if removed { row.base.as_ref() } else { row.current.as_ref() };
            let Some(side) = side else { continue };
            let Some(owner) = side.owner.clone().filter(|owner| owner.manifest.as_deref().is_some_and(|m| m.ends_with("Cargo.toml"))) else {
                if side.owner.is_none() {
                    stage.limit(CoverageStage::References, CoverageScope::Path { path: side.path.clone() }, CoverageReason::UnsupportedPackage, None);
                }
                continue;
            };
            let manifest = manifest_path(root, &owner.dir);
            let span = change.current.as_ref().or(change.base.as_ref()).map(|side| side.span.clone()).unwrap_or_default();
            origins.push(Origin {
                root: seeds.len(),
                package: manifest,
                seed: super::super::seed_of(language, change),
                base_id: if removed { change.base.as_ref().map(|base| base.id.clone()) } else { None },
                export: None,
            });
            seeds.push(SeedEvidence {
                package: owner,
                path: side.path.clone(),
                change: change.kind,
                classes: change.classes.clone(),
                name: change.name.clone(),
                qualified_name: change.qualified_name.clone(),
                symbol_kind: change.symbol_kind,
                span,
                tests: Vec::new(),
                dependents: Vec::new(),
                gaps: SearchGaps::default(),
            });
        }
    }

    // Base packages: removed declarations' providers and their base
    // consumers, changed packages (for the export delta), and the base
    // owners of paths the working tree no longer has (for their readers).
    let mut base = SideInventories::default();
    let mut attempted: BTreeSet<PathBuf> = BTreeSet::new();
    let blobs: HashMap<PathBuf, Vec<u8>> =
        request.base_blobs.iter().map(|(path, bytes)| (base_path(root, path), bytes.clone())).collect();
    let mut capture_base = |stage: &mut Stage<'_>, base: &mut SideInventories, wanted: &BTreeSet<PathBuf>| {
        let Some(tree) = request.base_tree else { return };
        for (dir, manifest) in &base_manifests {
            let path = &base_paths[dir];
            if !wanted.contains(path) || manifest.package.is_none() || !attempted.insert(path.clone()) {
                continue;
            }
            let owner = base_owner_of.get(path).cloned().or_else(|| current.owners.get(path).cloned()).unwrap_or_else(|| PackageOwner {
                dir: dir.clone(),
                manifest: Some(join_git(dir, "Cargo.toml").escaped()),
                name: manifest.package.as_ref().and_then(|package| package.name.clone()).unwrap_or_else(|| dir.clone()),
                area: area_of(dir),
            });
            let scope = package_scope(root, &owner, path);
            let reused = blobs.iter().filter(|(blob, _)| blob.starts_with(&scope.root)).map(|(blob, bytes)| (blob.clone(), bytes.clone())).collect();
            match PackageInventory::capture_base(scope, tree, reused) {
                Ok(inventory) => {
                    base.owners.insert(path.clone(), owner);
                    base.inventories.insert(path.clone(), inventory);
                }
                Err(error) => stage.skipped(CoverageStage::References, dir, CoverageReason::ReadFailed, error.to_string()),
            }
        }
    };
    let removed_providers: BTreeSet<PathBuf> =
        origins.iter().filter(|origin| origin.seed.id.is_none()).map(|origin| origin.package.clone()).collect();
    let mut wanted: BTreeSet<PathBuf> = evidence::dependents_of(&base_edges, &removed_providers);
    wanted.extend(removed_providers);
    wanted.extend(changed.iter().cloned());
    capture_base(&mut stage, &mut base, &wanted);

    // Export deltas of changed packages with a changed Rust source.
    let rust_changed: BTreeSet<PathBuf> = request
        .rows
        .iter()
        .filter(|row| row.language == Some(ProgrammingLanguage::Rust))
        .flat_map(|row| [&row.base, &row.current])
        .flatten()
        .filter_map(|side| side.owner.as_ref()?.manifest.as_ref().filter(|manifest| manifest.ends_with("Cargo.toml")).map(|manifest| root.join(manifest)))
        .collect();
    let changes: Vec<&SymbolChange> = request.rows.iter().flat_map(|row| &row.declarations).collect();
    let mut deltas: BTreeMap<PathBuf, ExportDelta> = BTreeMap::new();
    for manifest in &rust_changed {
        let Some(owner) = current.owners.get(manifest).or_else(|| base.owners.get(manifest)).or_else(|| base_owner_of.get(manifest)) else { continue };
        let current_view = current.inventories.get(manifest).map(|inventory| export_view(inventory, request.cache)).unwrap_or_default();
        let base_view = base.inventories.get(manifest).map(|inventory| export_view(inventory, request.cache)).unwrap_or_default();
        let mut limits: BTreeSet<_> = current_view.limits.clone();
        if base.inventories.contains_key(manifest) {
            limits.extend(base_view.limits.iter().copied());
        }
        // A package without a library on both sides exports nothing.
        let no_library = |view: &ExportView| view.limits.contains(&crate::blast_radius::ExportLimit::NoLibrary);
        if no_library(&current_view) && (no_library(&base_view) || !base.inventories.contains_key(manifest)) {
            limits.remove(&crate::blast_radius::ExportLimit::NoLibrary);
        }
        if !limits.is_empty() {
            let detail = limits.iter().map(|limit| format!("{limit:?}")).collect::<Vec<_>>().join(", ");
            stage.limit(CoverageStage::Declarations, CoverageScope::Package { dir: owner.dir.clone() }, CoverageReason::ExportsLimited, Some(detail));
        }
        let changes = export_delta(root, &base_view, &current_view, &changes);
        deltas.insert(manifest.clone(), ExportDelta { changes, limits: limits.into_iter().collect() });
    }
    // A path whose base binding is gone or different is traced through the
    // base: its providers are captured above, its consumers here.
    let mut export_origins: Vec<(PathBuf, usize, Origin)> = Vec::new();
    for (manifest, delta) in &deltas {
        for (at, (change, path)) in delta.changes.iter().enumerate() {
            let lost = change.base.is_some()
                && (change.current.is_none() || change.kind == ExportChangeKind::AliasRedirected);
            let Some(name) = path.last().filter(|_| lost) else { continue };
            let seed = ReferenceSeed {
                file: manifest.clone(),
                language: ProgrammingLanguage::Rust,
                id: None,
                name: name.clone(),
                qualified_name: change.path.clone(),
                kind: SymbolKindV2::Unknown,
                scope: SymbolScope::Item,
                container_name: None,
            };
            let origin = Origin { root: 0, package: manifest.clone(), seed, base_id: None, export: Some(path.clone()) };
            export_origins.push((manifest.clone(), at, origin));
        }
    }
    let export_providers: BTreeSet<PathBuf> = export_origins.iter().map(|(manifest, ..)| manifest.clone()).collect();
    capture_base(&mut stage, &mut base, &evidence::dependents_of(&base_edges, &export_providers));

    // Reads of every changed path, on the current side and, for paths the
    // working tree no longer has, in their base owner.
    let mut records = Records::new(request.cache);
    let targets = read_targets(request.rows, request.transclusions);
    let mut reads: Vec<ReadEvidence> = Vec::new();
    let mut read_origins: Vec<(usize, Origin)> = Vec::new();
    let mut reader_targets: Vec<Vec<crate::package::references::input_reads::ReadTarget>> = Vec::new();
    if !targets.is_empty() {
        for (manifest, inventory) in &current.inventories {
            let owner = &current.owners[manifest];
            let any_rust = inventory.files.iter().any(|file| file.source.language() == ProgrammingLanguage::Rust);
            if !inventory.files.iter().any(|file| file.source.language() == ProgrammingLanguage::Rust && may_read(file.source.source())) {
                if any_rust {
                    stage.searched(CoverageStage::InputReads, &owner.dir);
                }
                continue;
            }
            let report = package_input_reads(inventory, root, request.cache);
            stage.read_failures(&owner.dir, &report.failed);
            for read in &report.reads {
                for target in &targets {
                    if !read.matches(&target.text) {
                        continue;
                    }
                    let origin = read.owner.as_ref().and_then(|reader| records.seed(inventory, &read.reader, &reader.id));
                    let mut followed = false;
                    if let Some(seed) = origin {
                        followed = true;
                        read_origins.push((reads.len(), Origin { root: 0, package: manifest.clone(), seed, base_id: None, export: None }));
                    }
                    reader_targets.push(read.targets.clone());
                    reads.push(read_evidence(root, target, ReadSide::Current, Some(owner.clone()), read, followed, false));
                }
            }
        }
        for (manifest, inventory) in &base.inventories {
            let base_targets: Vec<&ReadTarget> = targets.iter().filter(|target| target.gone).collect();
            if base_targets.is_empty() || !inventory.files.iter().any(|file| may_read(file.source.source())) {
                continue;
            }
            let owner = base.owners.get(manifest).cloned();
            let report = package_input_reads(inventory, root, request.cache);
            for read in &report.reads {
                for target in &base_targets {
                    if !read.matches(&target.text) {
                        continue;
                    }
                    let reader = git_path_of(root, &read.reader);
                    let known = reads.iter().any(|known| {
                        known.path == target.path
                            && Some(&known.reader) == reader.as_ref()
                            && known.owner.as_ref().map(|owner| &owner.qualified_name) == read.owner.as_ref().map(|owner| &owner.qualified_name)
                    });
                    if known {
                        continue;
                    }
                    // A base reader is placed through the same declaration
                    // in the working tree, when it survives there.
                    let mut surviving = match (&read.owner, current.inventories.get(manifest)) {
                        (Some(reader), Some(inventory)) => records.seeds_named(inventory, &read.reader, &reader.qualified_name),
                        _ => Vec::new(),
                    };
                    let removed = read.owner.is_some() && surviving.is_empty();
                    let mut followed = false;
                    // Of several variants, nothing says which one read the path.
                    if surviving.len() == 1
                        && let Some(seed) = surviving.pop()
                    {
                        followed = true;
                        read_origins.push((reads.len(), Origin { root: 0, package: manifest.clone(), seed, base_id: None, export: None }));
                    }
                    reader_targets.push(Vec::new());
                    reads.push(read_evidence(root, target, ReadSide::Base, owner.clone(), read, followed, removed));
                }
            }
        }
    }

    // One walk for every changed declaration, reader and lost export.
    let seed_count = seeds.len();
    let export_start = seed_count + reads.len();
    origins.extend(read_origins.into_iter().map(|(at, mut origin)| {
        origin.root = seed_count + at;
        origin
    }));
    let roots = export_start + export_origins.len();
    let export_slots: Vec<(PathBuf, usize)> = export_origins.iter().map(|(manifest, at, _)| (manifest.clone(), *at)).collect();
    origins.extend(export_origins.into_iter().enumerate().map(|(at, (_, _, mut origin))| {
        origin.root = export_start + at;
        origin
    }));
    let walk = evidence::walk(
        &EvidenceWalk {
            current: WalkSide { packages: current.inventories.iter().map(|(path, inventory)| (path.clone(), inventory)).collect(), edges: &current_edges },
            base: request.base_tree.map(|_| WalkSide {
                packages: base.inventories.iter().map(|(path, inventory)| (path.clone(), inventory)).collect(),
                edges: &base_edges,
            }),
            depth: request.depth,
            cache: request.cache,
        },
        origins,
        roots,
    );
    let convert = Convert { root, current: &current.owners, base: &base.owners };
    for (at, found) in walk.roots.iter().enumerate() {
        if at < seed_count {
            let seed = &mut seeds[at];
            seed.tests = convert.tests(found, false);
            seed.dependents = convert.dependents(found);
            seed.gaps = SearchGaps {
                unexpanded_helpers: found.gaps.unexpanded_helpers,
                name_only_helper_sites_unfollowed: found.gaps.name_only_helper_sites_unfollowed,
                ownerless_sites_without_tests: found.gaps.ownerless_sites_without_tests,
                unresolved_placement_sites: found.gaps.unresolved_placement_sites,
            };
        } else if at < export_start {
            let read = &mut reads[at - seed_count];
            read.tests = convert.tests(found, true);
            read.dependents = convert.dependents(found);
            read.callers_uncertain = found.callers_uncertain;
        } else {
            let (manifest, change) = &export_slots[at - export_start];
            if let Some((change, _)) = deltas.get_mut(manifest).and_then(|delta| delta.changes.get_mut(*change)) {
                change.tests = convert.tests(found, false);
                change.dependents = convert.dependents(found);
            }
        }
    }
    for (read, targets) in reads.iter_mut().zip(&reader_targets) {
        finish_read(read, targets);
    }
    reads.sort_by(|left, right| {
        (&left.path, left.side, &left.reader, left.span.start_byte, &left.through)
            .cmp(&(&right.path, right.side, &right.reader, right.span.start_byte, &right.through))
    });

    refine_workspace_inputs(build_inputs, request, &current, &base_manifests);

    // Packages: the ones the change is in (they own a changed row, ship or may
    // ship a changed file another package owns, or inherit a changed build input)
    // and every in-checkout dependent of them.
    let mut packages: BTreeMap<PathBuf, PackageEvidence> = BTreeMap::new();
    let embedders = reads.iter().filter(|read| read.role == ReadRole::ShippedEmbed || read.may_ship).filter_map(|read| read.package.as_ref());
    let affected = build_inputs.iter().flat_map(|input| &input.affected);
    let mut listed: BTreeSet<PathBuf> = changed.clone();
    listed.extend(embedders.chain(affected).filter_map(|owner| owner.manifest.as_deref()).filter(|manifest| manifest.ends_with("Cargo.toml")).map(|manifest| root.join(manifest)));
    let sources = listed.clone();
    listed.extend(evidence::dependents_of(&current_edges, &sources));
    listed.extend(evidence::dependents_of(&base_edges, &sources));
    for manifest in &listed {
        let Some(owner) = current.owners.get(manifest).or_else(|| base.owners.get(manifest)).or_else(|| base_owner_of.get(manifest)).cloned() else { continue };
        let mut dependents: BTreeSet<PathBuf> = BTreeSet::new();
        for edges in [&current_edges, &base_edges] {
            for (consumer, list) in &edges.edges {
                if list.iter().any(|edge| &edge.provider == manifest) {
                    dependents.insert(consumer.clone());
                }
            }
        }
        let dependents = dependents
            .iter()
            .filter_map(|consumer| current.owners.get(consumer).or_else(|| base.owners.get(consumer)).cloned())
            .collect();
        let package_seeds: Vec<usize> = seeds.iter().enumerate().filter(|(_, seed)| manifest_path(root, &seed.package.dir) == *manifest).map(|(at, _)| at).collect();
        let delta = deltas.remove(manifest).unwrap_or_default();
        packages.insert(manifest.clone(), PackageEvidence {
            owner,
            changed: changed.contains(manifest),
            seeds: package_seeds,
            exports: delta.changes.into_iter().map(|(change, _)| change).collect(),
            export_limits: delta.limits,
            dependents,
        });
    }

    // Coverage of the searches, per package.
    for (manifest, found) in &walk.packages {
        let Some(owner) = current.owners.get(manifest).or_else(|| base.owners.get(manifest)) else { continue };
        let scope = CoverageScope::Package { dir: owner.dir.clone() };
        let mut limited = false;
        for file in &found.limited_files {
            limited = true;
            stage.limit(CoverageStage::References, scope.clone(), CoverageReason::ParseFailed, Some(rel(root, &file.path)));
        }
        for file in &found.inaccessible {
            limited = true;
            stage.limit(CoverageStage::References, scope.clone(), CoverageReason::ReadFailed, Some(rel(root, &file.path)));
        }
        for limit in &found.config_limits {
            limited = true;
            stage.limit(CoverageStage::References, scope.clone(), CoverageReason::ConfigLimited, Some(limit.reason.clone()));
        }
        if found.depth_truncated {
            limited = true;
            stage.limit(CoverageStage::References, scope.clone(), CoverageReason::DepthTruncated, Some(format!("depth {}", request.depth)));
        }
        if found.searched && !limited {
            stage.searched(CoverageStage::References, &owner.dir);
        }
        let mut cross_limited = false;
        for limit in &found.cross_limits {
            cross_limited = true;
            let (reason, detail) = match limit {
                CrossLimit::Edge(edge) => (CoverageReason::DependencyEdgeLimited, format!("{}: {}{}", edge_kind(edge.kind), rel(root, &edge.manifest), edge.pointer)),
                CrossLimit::IncompleteSources(manifest) => (CoverageReason::IncompleteSources, rel(root, manifest)),
                CrossLimit::ProviderNotCaptured(manifest) => (CoverageReason::ProviderNotCaptured, rel(root, manifest)),
            };
            stage.limit(CoverageStage::Dependents, scope.clone(), reason, Some(detail));
        }
        if !cross_limited {
            stage.searched(CoverageStage::Dependents, &owner.dir);
        }
    }
    for limitation in current_edges.limitations.iter().chain(&base_edges.limitations) {
        let Some(owner) = current.owners.get(&limitation.manifest).or_else(|| base.owners.get(&limitation.manifest)) else { continue };
        if !listed.contains(&limitation.manifest) {
            continue;
        }
        let detail = format!("{}: {}{}", edge_kind(limitation.kind), rel(root, &limitation.manifest), limitation.pointer);
        stage.limit(CoverageStage::Dependents, CoverageScope::Package { dir: owner.dir.clone() }, CoverageReason::DependencyEdgeLimited, Some(detail));
    }
    for stage_kind in [CoverageStage::References, CoverageStage::InputReads, CoverageStage::Dependents] {
        stage.coverage.insert(CoverageEntry { stage: stage_kind, scope: CoverageScope::Repository, status: CoverageStatus::Searched, reason: None, detail: None });
    }

    let modules = ModuleRoutes::new(root, current.inventories, base.inventories, &changed);
    CodeEvidence { packages: packages.into_values().collect(), seeds, reads, modules }
}

/// One package's export delta, each change with the path below its library.
#[derive(Default)]
struct ExportDelta {
    changes: Vec<(ExportChange, Vec<String>)>,
    limits: Vec<crate::blast_radius::ExportLimit>,
}

/// Coverage writes of this stage.
struct Stage<'c> {
    root: &'c Path,
    coverage: &'c mut BTreeSet<CoverageEntry>,
}

impl Stage<'_> {
    fn limit(&mut self, stage: CoverageStage, scope: CoverageScope, reason: CoverageReason, detail: Option<String>) {
        self.coverage.insert(CoverageEntry { stage, scope, status: CoverageStatus::Limited, reason: Some(reason), detail });
    }

    fn skipped(&mut self, stage: CoverageStage, dir: &str, reason: CoverageReason, detail: String) {
        self.coverage.insert(CoverageEntry {
            stage,
            scope: CoverageScope::Package { dir: dir.to_owned() },
            status: CoverageStatus::Skipped,
            reason: Some(reason),
            detail: (!detail.is_empty()).then_some(detail),
        });
    }

    fn searched(&mut self, stage: CoverageStage, dir: &str) {
        self.coverage.insert(CoverageEntry {
            stage,
            scope: CoverageScope::Package { dir: dir.to_owned() },
            status: CoverageStatus::Searched,
            reason: None,
            detail: None,
        });
    }

    /// Sources a capture could not read limit the reference search.
    fn inaccessible(&mut self, dir: &str, inventory: &PackageInventory) {
        for file in &inventory.inaccessible {
            let reason = if file.message.contains("refused by the read observer") {
                CoverageReason::ReadDenied
            } else {
                CoverageReason::ReadFailed
            };
            let detail = Some(rel(self.root, &file.path));
            self.limit(CoverageStage::References, CoverageScope::Package { dir: dir.to_owned() }, reason, detail);
        }
    }

    fn read_failures(&mut self, dir: &str, failed: &[crate::package::references::InaccessibleSource]) {
        if failed.is_empty() {
            self.searched(CoverageStage::InputReads, dir);
        }
        for file in failed {
            let detail = Some(rel(self.root, &file.path));
            self.limit(CoverageStage::InputReads, CoverageScope::Package { dir: dir.to_owned() }, CoverageReason::ReadFailed, detail);
        }
    }
}

fn edge_kind(kind: EdgeLimitKind) -> String {
    serde_json::to_value(kind).ok().and_then(|value| value.as_str().map(str::to_owned)).unwrap_or_default()
}

/// One path the reads are matched against, and the changed path a match
/// is reported for.
struct ReadTarget {
    /// The changed path.
    path: GitPath,
    /// The path a read must name: `path` itself, or a document that
    /// transcludes it.
    text: String,
    change: LedgerChangeKind,
    /// The working tree no longer has the path.
    gone: bool,
    /// The transclusion chain from the read document to `path`; empty for
    /// a direct read.
    through: Vec<GitPath>,
}

/// Every changed path of the ledger (a row's current path, and its base
/// path when the working tree no longer has it), then every document that
/// transcludes one of them.
fn read_targets(rows: &[LedgerRow], transclusions: &[Transclusion]) -> Vec<ReadTarget> {
    let mut targets = Vec::new();
    for row in rows {
        if let Some(side) = &row.current
            && let Some(text) = side.portable_path()
        {
            targets.push(ReadTarget { path: side.path.clone(), text: text.to_owned(), change: row.kind, gone: false, through: Vec::new() });
        }
        if let Some(side) = &row.base
            && row.current.as_ref().is_none_or(|current| current.path != side.path)
            && let Some(text) = side.portable_path()
        {
            targets.push(ReadTarget { path: side.path.clone(), text: text.to_owned(), change: row.kind, gone: true, through: Vec::new() });
        }
    }
    for transclusion in transclusions {
        let row = rows.iter().find(|row| [&row.current, &row.base].into_iter().flatten().any(|side| side.path == transclusion.target));
        let (Some(row), Ok(text)) = (row, std::str::from_utf8(transclusion.document.as_bytes())) else { continue };
        // The document is read from the working tree, whatever happened to
        // the target.
        targets.push(ReadTarget {
            path: transclusion.target.clone(),
            text: text.to_owned(),
            change: row.kind,
            gone: false,
            through: transclusion.chain.clone(),
        });
    }
    targets
}

fn read_evidence(
    root: &Path,
    target: &ReadTarget,
    side: ReadSide,
    package: Option<PackageOwner>,
    read: &InputRead,
    followed: bool,
    reader_removed: bool,
) -> ReadEvidence {
    ReadEvidence {
        path: target.path.clone(),
        change: target.change,
        side,
        package,
        reader: report_path(root, &read.reader),
        owner: read.owner.clone(),
        span: read.fact.span.clone(),
        kind: read.fact.kind,
        directory_prefix: read.directory_prefix,
        targets: read.targets.clone(),
        role: read.role,
        followed,
        callers_uncertain: false,
        tests: Vec::new(),
        dependents: Vec::new(),
        binary_leads: Vec::new(),
        reader_removed,
        may_ship: read.may_ship,
        through: target.through.clone(),
    }
}

/// Adds whole-binary leads for each proved test target in which no test
/// could be narrowed, and decides the final role.
fn finish_read(read: &mut ReadEvidence, targets: &[crate::package::references::input_reads::ReadTarget]) {
    let package = read.package.as_ref().map(|owner| owner.name.clone());
    for target in targets {
        let testable = matches!(target.kind, CargoTargetKind::Lib | CargoTargetKind::ProcMacro | CargoTargetKind::Bin | CargoTargetKind::Test);
        if !target.test_context || !testable {
            continue;
        }
        let local = read.tests.iter().filter(|test| test.package.as_ref().map(|owner| &owner.dir) == read.package.as_ref().map(|owner| &owner.dir));
        let narrowed = local.into_iter().any(|test| match &test.placement {
            TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => {
                nextest.target.as_ref().is_some_and(|placed| placed.kind == target.kind && placed.name == target.name)
            }
            TestPlacement::Unplaced { .. } => false,
        });
        let Some(package) = package.as_ref().filter(|_| !narrowed) else { continue };
        let Some(binary) = target.name.as_deref() else { continue };
        let filter = nextest_binary_filter(package, target.kind, binary);
        let lead = BinaryLead { package: package.clone(), kind: target.kind, target: target.name.clone(), filter };
        if !read.binary_leads.contains(&lead) {
            read.binary_leads.push(lead);
        }
    }
    if read.role != ReadRole::ShippedEmbed && (!read.tests.is_empty() || !read.binary_leads.is_empty()) {
        read.role = ReadRole::TestRead;
    }
}

/// Turns walk results into the public evidence.
struct Convert<'c> {
    root: &'c Path,
    current: &'c BTreeMap<PathBuf, PackageOwner>,
    base: &'c BTreeMap<PathBuf, PackageOwner>,
}

impl Convert<'_> {
    fn owner(&self, manifest: &Path) -> Option<PackageOwner> {
        self.current.get(manifest).or_else(|| self.base.get(manifest)).cloned()
    }

    fn tests(&self, found: &RootFound, read: bool) -> Vec<WitnessedTest> {
        let mut tests = found.tests.iter().map(|test| self.test(test, read)).collect::<Vec<_>>();
        order_tests(&mut tests);
        tests
    }

    fn dependents(&self, found: &RootFound) -> Vec<PackageDependent> {
        let mut dependents = found.dependents.iter().map(|dependent| self.dependent(dependent)).collect::<Vec<_>>();
        dependents.sort_by(|left, right| {
            let key = |dependent: &PackageDependent| {
                (dependent.distance, dependent.package.as_ref().and_then(|owner| owner.manifest.clone()), dependent.path.clone(), dependent.span.start_byte)
            };
            key(left).cmp(&key(right))
        });
        dependents
    }

    fn test(&self, found: &FoundTest, read: bool) -> WitnessedTest {
        let test = &found.test;
        let kind = match (read, test.selection) {
            (true, _) => WitnessKind::InputRead,
            (false, TestSelection::ChangedTest) => WitnessKind::ChangedTest,
            (false, TestSelection::ReferencePath) => WitnessKind::Reference,
            (false, TestSelection::FileFallback) => WitnessKind::FileFallback,
        };
        let proof = match (kind, test.tier) {
            (WitnessKind::ChangedTest, _) => Proof::ChangedTest,
            (_, Some(tier)) => proof_of(tier),
            // The read itself is in the test.
            (WitnessKind::InputRead, None) if test.distance == 0 => Proof::Established,
            (_, None) => Proof::NameOnly,
        };
        WitnessedTest {
            package: self.owner(&found.package),
            path: report_path(self.root, &test.file),
            owner: test.owner.clone(),
            span: test.span.clone(),
            kind,
            proof,
            distance: test.distance,
            witness: found.steps.iter().map(|step| self.step(step)).collect(),
            placement: test.placement.clone(),
        }
    }

    fn step(&self, step: &Step) -> WitnessStep {
        WitnessStep {
            path: report_path(self.root, &step.step.file),
            owner: step.step.owner.clone(),
            span: step.step.span.clone(),
            site: step.step.site.clone(),
            dangling: step.step.dangling,
            crossings: step
                .hops
                .iter()
                .map(|hop| PackageCrossing {
                    consumer: rel(self.root, &hop.consumer),
                    alias: hop.alias.clone(),
                    provider: rel(self.root, &hop.provider),
                    dependency: hop.dependency,
                    pointer: hop.pointer.clone(),
                })
                .collect(),
            edge_limit: step.edge_limit,
        }
    }

    fn dependent(&self, found: &evidence::FoundDependent) -> PackageDependent {
        let dependent = &found.dependent;
        let witness = found.sites.first().map(|steps| steps[..steps.len().saturating_sub(1)].iter().map(|step| self.step(step)).collect()).unwrap_or_default();
        PackageDependent {
            package: self.owner(&found.consumer),
            distance: dependent.distance,
            proof: proof_of(dependent.tier),
            dangling: dependent.dangling,
            path: report_path(self.root, &dependent.path),
            owner: dependent.owner.clone(),
            span: dependent.span.clone(),
            witness,
            sites: found.sites.iter().filter_map(|steps| steps.last()).map(|step| self.step(step)).collect(),
        }
    }
}

fn proof_of(tier: Tier) -> Proof {
    match tier {
        Tier::Established => Proof::Established,
        Tier::Resolved => Proof::Resolved,
        Tier::NameOnly => Proof::NameOnly,
    }
}

/// Report order: distance, proof, package manifest, path, span, target
/// kind and name, runtime name.
fn order_tests(tests: &mut [WitnessedTest]) {
    tests.sort_by_cached_key(|test| {
        let nextest = match &test.placement {
            TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => Some(nextest),
            TestPlacement::Unplaced { nextest, .. } => nextest.as_ref(),
        };
        let target = nextest.and_then(|nextest| nextest.target.as_ref());
        (
            test.distance,
            test.proof,
            test.package.as_ref().and_then(|owner| owner.manifest.clone()),
            test.path.clone(),
            test.span.start_byte,
            target.map(|target| target.kind),
            target.and_then(|target| target.name.clone()),
            nextest.and_then(|nextest| nextest.test_name.clone()),
            test.kind,
        )
    });
}

/// The export changes between two views of one package, each with its path
/// below the library.
fn export_delta(root: &Path, base: &ExportView, current: &ExportView, changes: &[&SymbolChange]) -> Vec<(ExportChange, Vec<String>)> {
    let crate_name = current.crate_name.as_deref().or(base.crate_name.as_deref()).unwrap_or("crate");
    let modified = |path: &Path, qualified_name: &str, base_side: bool| {
        changes.iter().find(|change| {
            change.kind == ChangeKind::Modified
                && change.qualified_name == qualified_name
                && (if base_side { change.base.as_ref() } else { change.current.as_ref() }).is_some_and(|side| side.path == path)
        })
    };
    let binding = |entry: &ExportEntry| match &entry.target {
        ExportedTarget::Declaration { path, qualified_name, span, kind, .. } => ExportBinding::Declaration {
            path: report_path(root, path),
            qualified_name: qualified_name.clone(),
            kind: *kind,
            span: span.clone(),
        },
        ExportedTarget::External { crate_path } => ExportBinding::External { crate_path: crate_path.clone() },
    };
    let is_test = |entry: &ExportEntry| matches!(entry.target, ExportedTarget::Declaration { is_test: true, .. });
    let same_target = |left: &ExportEntry, right: &ExportEntry| match (&left.target, &right.target) {
        (
            ExportedTarget::Declaration { path: left_path, qualified_name: left_name, .. },
            ExportedTarget::Declaration { path: right_path, qualified_name: right_name, .. },
        ) => left_path == right_path && left_name == right_name,
        (ExportedTarget::External { crate_path: left }, ExportedTarget::External { crate_path: right }) => left == right,
        _ => false,
    };
    let mut paths: BTreeSet<&Vec<String>> = base.entries.keys().collect();
    paths.extend(current.entries.keys());
    let mut found = Vec::new();
    for path in paths {
        let (old, new) = (base.entries.get(path), current.entries.get(path));
        if old.is_some_and(is_test) && new.is_none_or(is_test) || new.is_some_and(is_test) && old.is_none() {
            continue;
        }
        let kind = match (old, new) {
            (Some(old), Some(new)) if same_target(old, new) => match &new.target {
                ExportedTarget::Declaration { path, qualified_name, .. } => {
                    let Some(change) = modified(path, qualified_name, false) else { continue };
                    if !change.classes.contains(&ChangeClass::Signature) {
                        continue;
                    }
                    ExportChangeKind::SignatureChanged
                }
                ExportedTarget::External { .. } => continue,
            },
            (Some(_), Some(_)) => ExportChangeKind::AliasRedirected,
            (None, Some(new)) => match &new.target {
                _ if new.alias => ExportChangeKind::AliasAdded,
                ExportedTarget::Declaration { path, qualified_name, .. } if modified(path, qualified_name, false).is_some() => {
                    ExportChangeKind::VisibilityChanged
                }
                _ => ExportChangeKind::Added,
            },
            (Some(old), None) => match &old.target {
                _ if old.alias => ExportChangeKind::AliasRemoved,
                ExportedTarget::Declaration { path, qualified_name, .. } if modified(path, qualified_name, true).is_some() => {
                    ExportChangeKind::VisibilityChanged
                }
                _ => ExportChangeKind::Removed,
            },
            (None, None) => continue,
        };
        found.push((kind, path.clone(), old.map(binding), new.map(binding)));
    }
    for change in changes {
        let types = |view: &ExportView, side: Option<&ChangeSide>| -> BTreeSet<Vec<String>> {
            side.map(|side| view.member_types(&side.path, &side.id).into_iter().cloned().collect()).unwrap_or_default()
        };
        let (was, is) = (types(base, change.base.as_ref()), types(current, change.current.as_ref()));
        for path in was.union(&is) {
            // A type that appears or disappears is itself the change.
            if !base.entries.contains_key(path) || !current.entries.contains_key(path) {
                continue;
            }
            let (old, new) = (was.contains(path), is.contains(path));
            let kind = match change.kind {
                ChangeKind::Added => ExportChangeKind::Added,
                ChangeKind::Removed => ExportChangeKind::Removed,
                ChangeKind::Modified if old != new => ExportChangeKind::VisibilityChanged,
                ChangeKind::Modified if change.classes.contains(&ChangeClass::Signature) => ExportChangeKind::SignatureChanged,
                ChangeKind::Modified => continue,
            };
            let binding = |side: &ChangeSide| ExportBinding::Declaration {
                path: report_path(root, &side.path),
                qualified_name: change.qualified_name.clone(),
                kind: change.symbol_kind,
                span: side.span.clone(),
            };
            let mut member = path.clone();
            member.push(change.name.clone());
            found.push((kind, member, change.base.as_ref().filter(|_| old).map(binding), change.current.as_ref().filter(|_| new).map(binding)));
        }
    }
    found.sort_by(|left, right| (&left.1, left.0).cmp(&(&right.1, right.0)));
    found
        .into_iter()
        .map(|(kind, path, base, current)| {
            let written = std::iter::once(crate_name).chain(path.iter().map(String::as_str)).collect::<Vec<_>>().join("::");
            (ExportChange { kind, path: written, base, current, tests: Vec::new(), dependents: Vec::new() }, path)
        })
        .collect()
}

/// Narrows a changed workspace manifest's `needs_review` when the only
/// change is to `[workspace.dependencies]`: a member that inherits a
/// changed entry (on either side) is affected, one whose current manifest
/// could not be read stays for review, and any other is cleared.
fn refine_workspace_inputs(
    inputs: &mut [BuildInputChange],
    request: &CodeRequest<'_, '_>,
    current: &SideInventories,
    base_manifests: &BTreeMap<String, CargoManifest>,
) {
    for input in inputs.iter_mut().filter(|input| input.kind == BuildInputKind::WorkspaceManifest) {
        let Some(base) = request.base_blobs.get(&input.path) else { continue };
        let Some(CurrentRead::Bytes(now)) = request.current_reads.get(&input.path) else { continue };
        let Some(keys) = changed_workspace_dependencies(base, now) else { continue };
        let uses = |manifest: &CargoManifest| {
            manifest.dependencies.iter().any(|dependency| dependency.source == CargoDependencySource::Workspace && keys.contains(&dependency.key))
        };
        let mut review = Vec::new();
        for member in std::mem::take(&mut input.needs_review) {
            let manifest = manifest_path(request.root, &member.dir);
            let now = current
                .inventories
                .get(&manifest)
                .and_then(|inventory| inventory.config.files.get("Cargo.toml"))
                .and_then(|file| load_cargo_manifest(&file.path, &file.bytes).ok());
            if now.as_ref().is_some_and(uses) || base_manifests.get(&member.dir).is_some_and(uses) {
                input.affected.push(member);
            } else if now.is_none() {
                review.push(member);
            }
        }
        input.needs_review = review;
        input.affected.sort();
        input.affected.dedup();
    }
}

/// The `[workspace.dependencies]` keys whose entries differ between two
/// workspace manifests, or `None` when anything else differs too (or a
/// side does not parse).
fn changed_workspace_dependencies(base: &[u8], current: &[u8]) -> Option<BTreeSet<String>> {
    let parse = |bytes: &[u8]| {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut value = biscuit_file::Toml::from_str(text).ok()?.value().clone();
        if let Some(workspace) = value.get_mut("workspace").and_then(|workspace| workspace.as_table_mut()) {
            workspace.remove("dependencies");
        }
        let manifest = load_cargo_manifest(Path::new("Cargo.toml"), bytes).ok()?;
        Some((value, manifest.workspace_dependencies))
    };
    let (base_rest, base_entries) = parse(base)?;
    let (current_rest, current_entries) = parse(current)?;
    if base_rest != current_rest {
        return None;
    }
    let declared = |entry: &CargoDependency| {
        (entry.package.clone(), entry.renamed, entry.source.clone(), entry.optional, entry.features.clone())
    };
    let mut keys = BTreeSet::new();
    for entry in &base_entries {
        match current_entries.iter().find(|other| other.key == entry.key) {
            Some(other) if declared(other) == declared(entry) => {}
            _ => {
                keys.insert(entry.key.clone());
            }
        }
    }
    for entry in &current_entries {
        if !base_entries.iter().any(|other| other.key == entry.key) {
            keys.insert(entry.key.clone());
        }
    }
    Some(keys)
}

/// Every captured current read under the checkout, by file path, as an
/// inventory can take it.
fn current_captures(root: &Path, reads: &BTreeMap<GitPath, CurrentRead>) -> HashMap<PathBuf, CapturedSource> {
    reads
        .iter()
        .filter_map(|(path, read)| {
            let source = match read {
                CurrentRead::Bytes(bytes) => CapturedSource::Bytes(bytes.clone()),
                CurrentRead::Denied => CapturedSource::Unreadable("refused by the read observer".to_owned()),
                CurrentRead::Unreadable(message) => CapturedSource::Unreadable(message.clone()),
                CurrentRead::Missing => return None,
            };
            Some((base_path(root, path), source))
        })
        .collect()
}

/// The current bytes of the repository-relative `relative`: the ledger's
/// read when it changed, else one observed read.
fn read_current(
    root: &Path,
    relative: &str,
    reads: &BTreeMap<GitPath, CurrentRead>,
    observer: &dyn LocalReadObserver,
) -> Option<Vec<u8>> {
    let git_path = GitPath::new(relative.as_bytes().to_vec()).ok()?;
    match reads.get(&git_path) {
        Some(CurrentRead::Bytes(bytes)) => return Some(bytes.clone()),
        Some(_) => return None,
        None => {}
    }
    let path = root.join(relative);
    if !observer.admit(&path, LocalProbe::Path) {
        return None;
    }
    match std::fs::read(&path) {
        Ok(bytes) => {
            observer.observe(&path, LocalReadOutcome::Read { bytes: bytes.len() });
            Some(bytes)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            observer.observe(&path, LocalReadOutcome::Missing);
            None
        }
        Err(error) => {
            observer.observe(&path, LocalReadOutcome::Failed { message: &error.to_string() });
            None
        }
    }
}

/// The base blob at `path`: the ledger's when it changed, else one tree
/// read.
fn base_bytes(tree: &BaseTree, blobs: &BTreeMap<GitPath, Vec<u8>>, path: &GitPath) -> Option<Vec<u8>> {
    if let Some(bytes) = blobs.get(path) {
        return Some(bytes.clone());
    }
    match tree.snapshot().read_git_path(path) {
        Ok(CommittedEntry::Blob { bytes, .. }) => Some(bytes),
        _ => None,
    }
}

fn package_scope(root: &Path, owner: &PackageOwner, manifest: &Path) -> PackageScope {
    PackageScope {
        kind: ScopeKind::Package,
        root: native_dir(root, &owner.dir),
        name: Some(owner.name.clone()),
        manifest: Some(manifest.to_path_buf()),
    }
}

fn native_dir(root: &Path, dir: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    path.extend(dir.split('/').filter(|part| !part.is_empty()));
    path
}

/// The checkout-joined manifest path of the package at `dir`.
fn manifest_path(root: &Path, dir: &str) -> PathBuf {
    native_dir(root, dir).join("Cargo.toml")
}

fn join_git(dir: &str, name: &str) -> GitPath {
    let text = if dir.is_empty() { name.to_owned() } else { format!("{dir}/{name}") };
    GitPath::new(text.into_bytes()).unwrap_or_else(|_| fallback_path(Path::new(name)))
}

/// `path` (a captured file, so under `root`) as the report spells it.
fn report_path(root: &Path, path: &Path) -> GitPath {
    git_path_of(root, path).unwrap_or_else(|| fallback_path(path))
}

/// A Git path for a path no checkout-relative spelling exists for: its
/// normal components, lossily. Captured files are always under the root,
/// so this only keeps a malformed path from failing the report.
fn fallback_path(path: &Path) -> GitPath {
    let parts: Vec<String> = path
        .components()
        .filter_map(|component| match component {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().replace('\0', "")),
            _ => None,
        })
        .filter(|part| !part.is_empty())
        .collect();
    GitPath::new(parts.join("/").into_bytes())
        .or_else(|_| GitPath::new(b"unknown".to_vec()))
        .expect("a plain one-component path is valid")
}

/// `path` below `root` with `/` separators.
pub(super) fn rel(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(relative) => relative.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join("/"),
        Err(_) => path.display().to_string(),
    }
}

/// `path` (under `root`) as a Git path.
fn git_path_of(root: &Path, path: &Path) -> Option<GitPath> {
    let relative = path.strip_prefix(root).ok()?;
    let text: Vec<&str> = relative.iter().map(|part| part.to_str()).collect::<Option<_>>()?;
    GitPath::new(text.join("/").into_bytes()).ok()
}
