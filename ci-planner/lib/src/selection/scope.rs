//! `calculate_scope`: the canonical resolved plan for one event.
//!
//! Byte-compatible with the retired Python planner's `calculate_scope` and
//! its inner `select_group`. One document answers every downstream question: which
//! areas were selected and why, which packages contribute to each, and what
//! happens to each `{package, environment, gate}` cell (execute, reuse
//! verified evidence, or stand as a governed policy gap). The plan is checked
//! with `validate_resolved_plan` before it is returned.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::time::Instant;

use evidence_client::plan_contract::fields::GATES as SCHEMA_GATES;
use evidence_client::plan_contract::{
    PolicyDate, READABLE_PLAN_SCHEMA_VERSIONS, REFINED_PLAN_SCHEMA_VERSIONS, RESOLVED_PLAN_SCHEMA_VERSION,
    is_reporting_generation, validate_resolved_plan,
};

use crate::discovery::{
    MemberGraph, Packages, declared_target_kinds, direct_dependents, manifest_directory, member_dependency_graph,
    reverse_dependency_map, workspace_packages,
};
use crate::doc::{Json, Object, ObjectExt, strings};
use crate::error::{PlanError, Result};
use crate::host::{Revision, SourceTree, Tools, Workspace};
use crate::maintenance::{MaintenanceSuite, snapshot_problems, suppressed_paths, triggered};
use crate::inputs::recipes::{self, Declaration, Readers, declared_just_recipes, is_just_file};
use crate::inputs::scan::targets_from_metadata;
use crate::inputs::{
    RecipeChanges, Reference, archive_guard_selection_reason, change_inventory, declared_source_inputs, normalized_path, package_has_tests,
    input_references, source_paths_by_package, suite_owner_paths, worktree_reader,
};
use crate::policy::{applicable_skip_entries, load_skip_policy, package_area, rust_channel, truthy};
use crate::projection::{area_records, attach_rows, field, guard_owner_accounting, outcome_fields, str_field, update};
use crate::selection::anchors::{
    Group, anchor_row, apply_policy_delta, component_coverage, contract_cells, inherited_blockers, inherited_candidates, inherited_probe,
    merge_selections, reconcile_selected_dependents, required_contracts,
};
use crate::selection::changes::{Compiled, considered, unlisted_change};
use crate::selection::builds::{derive_build_records, fresh_output_guards, reporting_only_records, requirement_row};
use crate::selection::cells::{
    Members, Overlay, accepted_passes, add_test_code, archive_guard_lint_reason, archive_guard_only_selection, check_arguments,
    cell_key, closure_directories, dependent_seam, feature_args, maintenance_only_reason, maintenance_only_selection,
    native_closure, non_gating_package_record, package_cells,
    project_cell, seam_native, select_test_inputs, string_list, test_code_selection, whole_environment_evidence,
};
use crate::selection::portability::{Portability, SUPPLIERS, Verdict};
use crate::selection::readers::repr_str;
use crate::selection::schedule::{producing_environments, restore_environment, schedule_environments};
use crate::selection::test_code::{Analysis, Decision, PackageTests, TestCode, Unavailable};
use crate::tables::{
    ARCHIVE_GUARD_SUITE, AREA_DRIFT_MANIFEST, AREA_DRIFT_PATHS, AREA_DRIFT_PREFIXES, GATES, LINT_ENVIRONMENT, MATRIX_LIMIT,
    TEST_INPUT_ENVIRONMENT, suite_registry,
};

/// Everything `calculate_scope` takes beyond the checkout's own facts.
///
/// The default is the reference's defaults: no diff, no event, the null
/// revisions, and the compatible plan generation.
#[derive(Debug, Clone, PartialEq)]
pub struct ScopeInputs {
    /// Changed repository-relative paths.
    pub files: Vec<String>,
    /// `--all`.
    pub force_all: bool,
    /// The verified per-cell result set; only `outcome: "pass"` entries count.
    pub accepted_cells: Vec<Json>,
    pub accepted_environments: Vec<String>,
    /// Each forbidden environment's `{owner, reason, expiry, source}`.
    pub prohibitions: Object,
    pub evidence_rejections: Vec<String>,
    pub base: String,
    pub head: String,
    pub event: Option<String>,
    pub all_environments: bool,
    pub proven_event: Option<String>,
    /// The subset of `files` the diff reports as removed.
    pub deleted: Vec<String>,
    /// The old name of each renamed path (in neither list above).
    pub renamed_from: Vec<String>,
    /// A post-merge run's per-environment comparisons
    /// ([`crate::selection::anchors::coverage_anchor_groups`]).
    pub coverage_groups: Option<Vec<Group>>,
    /// A release-readiness plan's named candidates.
    pub release_packages: Option<Vec<String>>,
    /// The packages `release-plz.toml` enables.
    pub release_eligible: BTreeSet<String>,
    pub plan_generation: u32,
    /// `--environment`: an explicit environment set replacing the event split.
    pub selected_environments: Option<Vec<String>>,
    /// The `(files, deleted)` the change inventory reports when the selection
    /// reads a narrower diff (a conforming release comparison).
    pub inventory_changes: Option<(Vec<String>, Vec<String>)>,
    /// Packages whose Linux work the proven run only did in part, sorted;
    /// their ordinary Linux cells are planned beside a `proven_event`.
    pub restored: Vec<String>,
    /// Packages that get only their Linux lint cell there, because no other
    /// system's lint may stand for it; sorted, and none of `restored`.
    pub restored_lint: Vec<String>,
}

impl Default for ScopeInputs {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            force_all: false,
            accepted_cells: Vec::new(),
            accepted_environments: Vec::new(),
            prohibitions: Object::new(),
            evidence_rejections: Vec::new(),
            base: crate::NULL_OID.to_owned(),
            head: crate::NULL_OID.to_owned(),
            event: None,
            all_environments: false,
            proven_event: None,
            deleted: Vec::new(),
            renamed_from: Vec::new(),
            coverage_groups: None,
            release_packages: None,
            release_eligible: BTreeSet::new(),
            plan_generation: RESOLVED_PLAN_SCHEMA_VERSION,
            selected_environments: None,
            inventory_changes: None,
            restored: Vec::new(),
            restored_lint: Vec::new(),
        }
    }
}

/// A resolved plan, and whether its selection may be shared.
#[derive(Debug, Clone, PartialEq)]
pub struct ScopePlan {
    pub plan: Object,
    /// Why the plan is ordinary scope for want of an analysis another host
    /// might complete, so that this selection must not be published.
    pub withheld: Option<String>,
}

/// One diff's selection over the environments it plans for
/// (`select_group`'s dict), and the union of several
/// ([`merge_selections`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    pub files: Vec<String>,
    pub package_records: Vec<Object>,
    pub cells: Vec<Object>,
    /// Package IDs selected by their own source (or as release candidates).
    pub source_ids: BTreeSet<String>,
    /// Package IDs selected by a suite input (and the guard owner).
    pub suite_ids: BTreeSet<String>,
    /// Package IDs a changed test input selected.
    pub input_ids: BTreeSet<String>,
    /// Package IDs selected only by changed test code.
    pub test_code_ids: BTreeSet<String>,
    /// The ordinary cells of those packages this selection leaves out or
    /// narrows, as the plan's `reductions` state them, sorted.
    pub reductions: Vec<Object>,
    /// Unchanged direct reverse dependencies, reported and selected nowhere.
    pub reverse_ids: BTreeSet<String>,
    pub full_scope: bool,
    /// Every gate of [`GATES`] for a full-scope selection, otherwise none.
    pub full_gates: bool,
    pub inventory: Object,
    /// What selected the guard owner's lint cell, when this selection did.
    pub guard_reason: Option<String>,
}

/// One comparison [`Selector::select_group`] selects for.
#[derive(Clone, Copy, Default)]
struct Comparison<'a> {
    files: &'a [String],
    deleted: &'a [String],
    renamed_from: &'a [String],
    /// Every package, or every one of `only`.
    full: bool,
    only: Option<&'a BTreeSet<String>>,
    /// The ones among `only` that get only their lint cell.
    lint_only: Option<&'a BTreeSet<String>>,
    inventory: Option<&'a (Vec<String>, Vec<String>)>,
    /// The commit `files` is the difference from, when one is known.
    base: Option<&'a str>,
    /// What the change's test-only code requires, when the selection may be
    /// narrowed to it.
    test_code: Option<&'a TestCode>,
}

impl<'a> Comparison<'a> {
    /// `base` is the commit an unanchored group's difference starts from.
    fn of(group: &'a Group, base: &'a str) -> Self {
        // Every environment of an anchored group has the one anchor.
        let anchor = group.anchors.iter().next().and_then(|(_, entry)| entry.as_object()?.str_of("anchor"));
        Self {
            base: Some(anchor.unwrap_or(base)).filter(|base| *base != crate::NULL_OID),
            files: &group.files,
            deleted: &group.deleted,
            renamed_from: &group.renamed_from,
            full: group.full,
            only: group.packages.as_ref(),
            lint_only: Some(&group.lint_only),
            inventory: group.inventory.as_ref(),
            test_code: None,
        }
    }
}

/// The checkout facts one plan reads, loaded once.
struct Selector<'a> {
    workspace: &'a dyn Workspace,
    members: Members<'a>,
    policy: &'a Object,
    release_ids: &'a BTreeSet<String>,
    release_plan: bool,
    generation: u32,
    include_slow: BTreeSet<String>,
    source_inputs: BTreeMap<String, BTreeSet<String>>,
    /// By change list and base.
    searched: HashMap<(Vec<String>, Option<String>), Vec<Reference>>,
    tools: &'a dyn Tools,
    /// The planned commit, whose files the checkout has; `None` when unknown.
    head: Option<&'a str>,
    just_recipes: Vec<Declaration>,
    /// By change list and base.
    recipes: HashMap<(Vec<String>, Option<String>), Rc<RecipeChanges>>,
    /// The two sides of a comparison: the planned commit under `None`, and
    /// each base compared with it.
    trees: HashMap<Option<String>, Side>,
    /// By changed paths and base.
    compiled: HashMap<(BTreeSet<String>, Option<String>), Rc<Compiled>>,
    /// Why some change's use by the workspace was decided without the files
    /// of both sides, which another host may have.
    routes_unavailable: Option<String>,
    /// Changed files an include that cannot be followed might name.
    unplaced: BTreeSet<String>,
    /// What comparing recipes decided, for the diagnostics.
    recipe_notes: BTreeSet<String>,
    /// Why a comparison of recipes was given up for want of files another
    /// host may have.
    recipes_unavailable: Option<String>,
    /// The maintenance registrations this snapshot's policy puts in force.
    maintenance: Vec<&'static MaintenanceSuite>,
}

/// One side of a comparison, or why it cannot be read here.
type Side = Rc<std::result::Result<SourceTree, String>>;

impl Selector<'_> {
    fn policy_gates(&self, name: &str) -> Result<bool> {
        Ok(truthy(field(self.members.policy_of(name)?, "gates")?))
    }

    /// The files of `base`, or of the planned commit `head`.
    fn tree(&mut self, base: Option<&str>, head: &str) -> Side {
        let key = base.map(str::to_owned);
        if let Some(known) = self.trees.get(&key) {
            return Rc::clone(known);
        }
        let (name, revision) = base.map_or(("head", Revision::Checkout(head)), |base| ("base", Revision::Commit(base)));
        let side = Rc::new(match self.tools.source_tree(self.members.root, revision) {
            Ok(Some(tree)) => Ok(tree),
            Ok(None) => Err(format!("the {name}'s files are not all available")),
            Err(error) => Err(format!("the {name}'s files cannot be read: {error}")),
        });
        self.trees.insert(key, Rc::clone(&side));
        side
    }

    /// What the change of `paths` from `base` is to every package that
    /// compiles one of them, whatever event is planned. A side that cannot be
    /// read is left out of the answer, and [`Self::routes_unavailable`] says
    /// so.
    fn compiled(&mut self, paths: &BTreeSet<String>, base: Option<&str>) -> Rc<Compiled> {
        let Some(head) = self.head.filter(|_| considered(paths).next().is_some()) else { return Rc::default() };
        let key = (paths.clone(), base.map(str::to_owned));
        if let Some(known) = self.compiled.get(&key) {
            return Rc::clone(known);
        }
        let before = base.map(|base| self.tree(Some(base), head));
        let after = self.tree(None, head);
        for side in before.iter().chain([&after]) {
            if let Err(why) = &**side {
                self.routes_unavailable.get_or_insert_with(|| why.clone());
            }
        }
        let compiled = Rc::new(match &*after {
            Ok(after) => Compiled::of(before.as_deref().and_then(|side| side.as_ref().ok()), after, paths),
            Err(_) => Compiled::default(),
        });
        self.unplaced.extend(compiled.embeds.unplaced.iter().cloned());
        self.compiled.insert(key, Rc::clone(&compiled));
        compiled
    }

    /// What the change from `base` does to the recipes that select work.
    /// Whatever cannot be compared keeps every selection it could affect.
    fn recipe_changes(&mut self, changed: &[String], base: Option<&str>) -> Result<Rc<RecipeChanges>> {
        let key = (changed.to_vec(), base.map(str::to_owned));
        if let Some(known) = self.recipes.get(&key) {
            return Ok(Rc::clone(known));
        }
        let paths: BTreeSet<String> = changed.iter().map(|path| normalized_path(path)).collect();
        let relevant = paths.iter().any(|path| is_just_file(path));
        let changes = if relevant { self.compare_recipes(&paths, base)? } else { RecipeChanges::default() };
        self.recipe_notes.extend(changes.notes.iter().cloned());
        let changes = Rc::new(changes);
        self.recipes.insert(key, Rc::clone(&changes));
        Ok(changes)
    }

    fn compare_recipes(&mut self, paths: &BTreeSet<String>, base: Option<&str>) -> Result<RecipeChanges> {
        let root = self.members.root;
        let pairs = self.members.packages.pairs();
        let targets = targets_from_metadata(pairs.iter().map(|(_, package)| *package), &root.to_string_lossy().replace('\\', "/"))?;
        let reader = worktree_reader(self.workspace);
        let readers = Readers {
            declarations: &self.just_recipes,
            targets: &targets,
            reader: &reader,
            include_slow: &self.include_slow,
        };
        let (Some(base), Some(head), true) = (base, self.head, REFINED_PLAN_SCHEMA_VERSIONS.contains(&self.generation)) else {
            return recipes::uncompared(paths, &readers);
        };
        let side = |name: &str, revision| match self.tools.files(root, revision) {
            Ok(Some(tree)) => Ok(tree),
            Ok(None) => Err(format!("the {name}'s files are not all available")),
            Err(error) => Err(format!("the {name}'s files cannot be read: {error}")),
        };
        let compared = match side("base", Revision::Commit(base)).and_then(|base| Ok((base, side("head", Revision::Checkout(head))?))) {
            Ok((base, head)) => match recipes::compare(paths, &base, &head, &readers) {
                Ok(Some(changes)) => return Ok(changes),
                Ok(None) => "a Just file's contents are not available".to_owned(),
                Err(error) => format!("the Just files cannot be read: {error}"),
            },
            Err(why) => why,
        };
        let changes = recipes::uncompared(paths, &readers)?;
        self.recipes_unavailable.get_or_insert(compared);
        Ok(changes)
    }

    /// `select_group`: one diff's packages and cells over `cell_environments`.
    /// It reads no evidence and no constraint: its cells are the pre-overlay
    /// requirements, and projection decides their execution afterwards.
    fn select_group(&mut self, comparison: Comparison<'_>, cell_environments: &[Object]) -> Result<Selection> {
        let Comparison { files, deleted, renamed_from, full: full_scope, only, lint_only, inventory: inventory_of, base, test_code } = comparison;
        let root = self.members.root;
        let packages: &Packages = self.members.packages;
        let pairs = packages.pairs();
        // A registered maintenance file is not its directory owner's source:
        // its registration selects exactly its declared checks instead.
        let suppressed = suppressed_paths(&self.maintenance);
        let owned_files: Vec<String> =
            files.iter().filter(|path| !suppressed.contains(normalized_path(path).as_str())).cloned().collect();
        // Test-only code is not source: what it requires is `test_code`'s.
        let test_only = |path: &String| test_code.is_some_and(|code| code.test_only.contains(&normalized_path(path)));
        let owned_files: Vec<String> = owned_files.into_iter().filter(|path| !test_only(path)).collect();
        let source_paths = source_paths_by_package(&owned_files, root, &pairs)?;
        let changed: Vec<String> = files.iter().chain(renamed_from).cloned().collect();
        let recipes = if full_scope { Rc::default() } else { self.recipe_changes(&changed, base)? };
        let compared: BTreeSet<String> = changed.iter().chain(deleted).map(|path| normalized_path(path)).collect();
        let compiled = if full_scope { Rc::default() } else { self.compiled(&compared, base) };
        let search = (changed, base.map(str::to_owned));
        if !full_scope && !self.searched.contains_key(&search) {
            // Searched once per change list: the reporting view selects the
            // same diff a second time over more environments.
            let found = input_references(
                &search.0,
                self.workspace,
                &pairs,
                &worktree_reader(self.workspace),
                &self.include_slow,
                &self.source_inputs,
                &compiled.source_embeds(),
                None,
                &recipes,
            )?;
            let mut references = found.references;
            if let Some(head) = self.head.filter(|_| !compiled.embeds.tests.is_empty())
                && let Ok(tree) = &*self.tree(None, head)
            {
                references.extend(compiled.unseen_readers(&found.embeds, tree, &self.include_slow));
            }
            self.searched.insert(search.clone(), references);
        }
        let references: Vec<Reference> = if full_scope { Vec::new() } else { self.searched[&search].clone() };
        let source_of = |id: &str| source_paths.iter().find(|(owner, _)| owner == id).map(|(_, paths)| paths);

        // A changed file compiled into shipped code is that package's source.
        let mut embedded_paths: Vec<(String, Vec<String>)> = Vec::new();
        for reference in references.iter().filter(|reference| reference.product) {
            let id = self.members.id_of(&reference.package)?.to_owned();
            if source_of(&id).is_none() {
                match embedded_paths.iter_mut().find(|(owner, _)| *owner == id) {
                    Some((_, paths)) => paths.push(reference.path.clone()),
                    None => embedded_paths.push((id, vec![reference.path.clone()])),
                }
            }
        }
        let mut source_ids: BTreeSet<String> = source_paths.iter().map(|(id, _)| id.clone()).collect();
        source_ids.extend(embedded_paths.iter().map(|(id, _)| id.clone()));
        source_ids.extend(self.release_ids.iter().cloned());
        let mut compiled_into: BTreeMap<String, &str> = BTreeMap::new();
        for (package, why) in test_code.iter().flat_map(|code| &code.ordinary) {
            let id = self.members.id_of(package)?.to_owned();
            source_ids.insert(id.clone());
            compiled_into.insert(id, why);
        }
        let suite_paths = suite_owner_paths(files, &pairs, &recipes.settled_owners)?;
        // Packages that compile a changed file from outside its directory, or
        // embed it in a form the search above does not read.
        let mut consumers: BTreeMap<String, &str> = BTreeMap::new();
        for (package, why) in &compiled.embeds.shipped {
            consumers.entry(self.members.id_of(package)?.to_owned()).or_insert(why);
        }
        let changed_tests: Vec<(&String, String)>;
        if test_code.is_none() {
            for (package, why) in &compiled.code.ordinary {
                consumers.entry(self.members.id_of(package)?.to_owned()).or_insert(why);
            }
            changed_tests = compiled
                .code
                .tests
                .iter()
                .filter_map(|(package, files)| Some((package, format!("test code changed in {}, which {package} compiles", files.keys().next()?))))
                .collect();
            for (package, why) in &changed_tests {
                let id = self.members.id_of(package)?;
                // Its suites already run whole there, and no dependent
                // compiles its tests.
                if !suite_paths.iter().any(|(owner, _)| owner == id) {
                    consumers.entry(id.to_owned()).or_insert(why);
                }
            }
        }
        consumers.retain(|id, _| !source_ids.contains(id));
        source_ids.extend(consumers.keys().cloned());
        let mut suite_ids: BTreeSet<String> =
            suite_paths.iter().map(|(id, _)| id.clone()).filter(|id| !source_ids.contains(id)).collect();
        let reverse_map = reverse_dependency_map(self.members.graph, packages);

        let affected_ids: BTreeSet<String> = match (full_scope, only) {
            (true, None) => packages.ids().map(str::to_owned).collect(),
            (true, Some(only)) => only.iter().map(|name| self.members.id_of(name).map(str::to_owned)).collect::<Result<_>>()?,
            (false, _) => source_ids.union(&suite_ids).cloned().collect(),
        };
        // Anything else that selects the package covers all of its tests.
        let mut narrowed: BTreeMap<String, &PackageTests> = BTreeMap::new();
        for (package, tests) in test_code.iter().flat_map(|code| &code.narrowed) {
            let id = self.members.id_of(package)?.to_owned();
            if !affected_ids.contains(&id) {
                narrowed.insert(id, tests);
            }
        }
        let mut reverse_ids: BTreeSet<String> = direct_dependents(&source_ids, self.members.graph, packages)
            .into_iter()
            .filter(|id| !source_ids.contains(id) && !suite_ids.contains(id) && !narrowed.contains_key(id))
            .collect();
        // A dependent a changed test input selects builds its own test archive
        // against the changed package, which is the seam; it is never also
        // compiled as an unselected dependent.
        let mut input_reader_ids = BTreeSet::new();
        if cell_environments.iter().any(|entry| entry.str_of("name") == Some(TEST_INPUT_ENVIRONMENT)) {
            for reference in &references {
                if reference.product || reference.unit.is_none() {
                    continue;
                }
                let record = self.members.policy_of(&reference.package)?;
                if truthy(field(record, "gates")?) && string_list(record, "tiers")?.iter().any(|tier| tier == "L1") {
                    input_reader_ids.insert(self.members.id_of(&reference.package)?.to_owned());
                }
            }
        }

        // Decided before any seam exists, because its owner then holds a
        // record and must never be compiled as an unselected dependent.
        let scheduled: BTreeSet<String> =
            cell_environments.iter().map(|entry| str_field(entry, "name").map(str::to_owned)).collect::<Result<_>>()?;
        // A restored package's pull request ran the guard over this tree.
        let guard_reason =
            only.is_none().then(|| archive_guard_selection_reason(files, full_scope, deleted, &scheduled)).flatten();
        let guard_owner = suite_registry()
            .object_of(ARCHIVE_GUARD_SUITE)
            .and_then(|entry| entry.str_of("owner"))
            .ok_or_else(|| PlanError::runtime(format!("KeyError: '{ARCHIVE_GUARD_SUITE}'")))?
            .to_owned();
        let owner_gates = self
            .policy
            .object_of(&guard_owner)
            .and_then(|record| record.get("gates"))
            .is_some_and(truthy);
        let mut guard_owner_id = match &guard_reason {
            Some(_) if owner_gates => {
                let id = self.members.id_of(&guard_owner)?.to_owned();
                (!affected_ids.contains(&id) && !narrowed.contains_key(&id)).then_some(id)
            }
            _ => None,
        };

        // Registered maintenance checks an exact trigger selects, by owner,
        // for owners nothing else selected; a selected owner's ordinary
        // cells already carry every suite it claims.
        let maintenance_owners: Vec<(String, Vec<&'static MaintenanceSuite>, Vec<String>)> = if full_scope {
            Vec::new()
        } else {
            let mut changed_paths: BTreeSet<String> = BTreeSet::new();
            for path in files.iter().chain(deleted).chain(renamed_from) {
                changed_paths.insert(normalized_path(path));
            }
            let mut by_owner: BTreeMap<String, (Vec<&'static MaintenanceSuite>, BTreeSet<String>)> = BTreeMap::new();
            for suite in triggered(&self.maintenance, &changed_paths) {
                let id = self.members.id_of(suite.owner)?.to_owned();
                if affected_ids.contains(&id) {
                    continue;
                }
                if !self.policy_gates(suite.owner)? {
                    return Err(PlanError::Runtime(format!(
                        "maintenance suite '{}' is owned by {}, which sets gates = false, so its registered checks \
                         could never run",
                        suite.name, suite.owner
                    )));
                }
                let entry = by_owner.entry(id).or_default();
                entry.0.push(suite);
                entry.1.extend(suite.triggers().into_iter().filter(|path| changed_paths.contains(*path)).map(str::to_owned));
            }
            by_owner.into_iter().map(|(id, (suites, paths))| (id, suites, paths.into_iter().collect())).collect()
        };
        // The guard's lint cell joins a maintenance-only owner's lint cell.
        let guard_joins_maintenance =
            guard_owner_id.as_ref().is_some_and(|id| maintenance_owners.iter().any(|(owner, _, _)| owner == id));
        if guard_joins_maintenance {
            guard_owner_id = None;
        }

        let attributed_dependents = |package_id: &str| -> Result<Vec<String>> {
            let mut names = Vec::new();
            for dependent in reverse_map.get(package_id).into_iter().flatten() {
                // A narrowed dependent's lint cell compiles it against the
                // change, as an input reader's test build does.
                if affected_ids.contains(dependent)
                    || narrowed.contains_key(dependent)
                    || input_reader_ids.contains(dependent)
                    || guard_owner_id.as_deref() == Some(dependent.as_str())
                {
                    continue;
                }
                let name = self.members.name_of(dependent)?;
                // A `gates = false` member is a governed "CI launches nothing
                // for this package"; compiling it here would launch something.
                if self.policy_gates(name)? {
                    names.push(name.to_owned());
                }
            }
            names.sort();
            Ok(names)
        };
        let mut impacted: Vec<(String, String)> = affected_ids
            .iter()
            .map(|id| Ok((self.members.name_of(id)?.to_owned(), id.clone())))
            .collect::<Result<_>>()?;
        impacted.sort();

        let mut package_records: Vec<Object> = Vec::new();
        let mut cells: Vec<Object> = Vec::new();
        for (name, package_id) in &impacted {
            let mut record = self.members.policy_of(name)?.clone();
            let metadata = self.members.by_id(package_id)?;
            let area = package_area(&manifest_directory(root, metadata)?)?;
            let lint_only = lint_only.is_some_and(|names| names.contains(name));
            let reason = if lint_only {
                "restored after the merge: a lint on another system does not check all that Linux lint does".to_owned()
            } else if only.is_some() {
                "restored after the merge: the pull request ran only part of its Linux work".to_owned()
            } else if full_scope {
                "explicit full-scope request".to_owned()
            } else if self.release_ids.contains(package_id) {
                "release candidate named by the release package list".to_owned()
            } else if let Some(why) = compiled_into.get(package_id) {
                (*why).to_owned()
            } else if let Some(paths) = source_of(package_id) {
                format!("source change in {}", paths[0])
            } else if let Some((_, paths)) = embedded_paths.iter().find(|(id, _)| id == package_id) {
                format!("embedded file {} changed; {name} compiles it into shipped code", paths[0])
            } else if let Some(why) = consumers.get(package_id) {
                (*why).to_owned()
            } else {
                let paths = suite_paths
                    .iter()
                    .find(|(id, _)| id == package_id)
                    .map(|(_, paths)| paths)
                    .ok_or_else(|| PlanError::runtime(format!("KeyError: '{package_id}'")))?;
                format!("suite input {} selects its registered owner", paths[0])
            };
            if !truthy(field(&record, "gates")?) {
                package_records.push(non_gating_package_record(&record, &area, &reason)?);
                continue;
            }

            if lint_only {
                record.insert("tiers", Json::Array(Vec::new()));
            }
            let target_kinds = declared_target_kinds(metadata)?;
            // A restored package gets the cells full scope would plan for it,
            // and full scope attributes no dependent to any package.
            let seam = if suite_ids.contains(package_id) || only.is_some() {
                None
            } else {
                dependent_seam(&attributed_dependents(package_id)?, &self.members)?
            };
            let mut unimplemented = None;
            if let Some(marker) = record.get("unimplemented").filter(|value| truthy(value)).cloned() {
                let tests_found = package_has_tests(self.workspace, metadata)?;
                unimplemented = Some(crate::obj! { "reason" => marker, "tests_found" => tests_found });
                if !tests_found {
                    // No test cell: a run of zero tests is indistinguishable
                    // from a broken filter and fails completion. Lint still
                    // compiles every target.
                    record.insert("tiers", Json::Array(Vec::new()));
                }
            }
            let dependents = match &seam {
                Some(seam) => string_list(seam, "dependents")?,
                None => Vec::new(),
            };
            let mut owned = package_cells(
                &record,
                &area,
                &target_kinds,
                cell_environments,
                &Overlay::default(),
                &dependents,
                self.generation,
            )?;
            if lint_only {
                owned.retain(|cell| cell.str_of("gate") == Some("lint"));
                // The package's record keeps another environment's reason.
                for cell in &mut owned {
                    let gate = str_field(cell, "selection_reason")?.to_owned();
                    cell.insert("selection_reason", format!("{gate}; {reason}"));
                }
            }
            let features = feature_args(&record)?;
            let gates: Vec<&str> = SCHEMA_GATES
                .iter()
                .copied()
                .filter(|gate| owned.iter().any(|cell| cell.str_of("gate") == Some(gate)))
                .collect();
            cells.extend(owned);
            let mut package_record = crate::obj! {
                "package" => name.as_str(),
                "area" => area.as_str(),
                "selection_reason" => reason,
                "gates" => strings(&gates),
                "targets" => strings(&target_kinds),
                "tiers" => field(&record, "tiers")?.clone(),
                "test_args" => features.as_str(),
                "check_args" => check_arguments(name, &target_kinds, &features),
                "l2_backends" => field(&record, "l2_backends")?.clone(),
                "runner_tools" => field(&record, "runner_tools")?.clone(),
                "companion_suites" => field(&record, "companion_suites")?.clone(),
                "archive_includes" => field(&record, "archive_includes")?.clone(),
                "sidecars" => field(&record, "sidecars")?.clone(),
                "l1_include_slow" => field(&record, "l1_include_slow")?.clone(),
                "requires_toolchain" => field(&record, "requires_toolchain")?.clone(),
                "native" => native_closure(package_id, &self.members)?,
                "input_paths" => strings(closure_directories(package_id, &self.members)?),
            };
            if let Some(unimplemented) = unimplemented {
                package_record.insert("unimplemented", unimplemented);
            }
            if let Some(mut seam) = seam {
                seam.insert("native", strings(seam_native(&dependents, &self.members)?));
                package_record.insert("dependent_seam", seam);
            }
            package_records.push(package_record);
        }

        let (described, described_deleted) = match inventory_of {
            Some((files, deleted)) => (files.as_slice(), deleted.as_slice()),
            None => (files, deleted),
        };
        let inventory = if self.release_plan {
            crate::obj! {
                "diff_available" => false,
                "reason" => "release-readiness plan for named release candidates; no diff was consulted",
            }
        } else {
            change_inventory(described, full_scope, described_deleted)
        };
        // An already-selected owner needs nothing: its ordinary lint cell
        // carries the guard because its manifest declares the suite.
        if let Some(owner_id) = &guard_owner_id {
            // The seam the owner was kept out of above: every gating package
            // whose own seam would otherwise have compiled it.
            let mut compiled_against = Vec::new();
            if !input_reader_ids.contains(owner_id) {
                for package_id in affected_ids.difference(&suite_ids) {
                    let name = self.members.name_of(package_id)?;
                    if reverse_map.get(package_id).is_some_and(|dependents| dependents.contains(owner_id))
                        && self.policy_gates(name)?
                    {
                        compiled_against.push(name.to_owned());
                    }
                }
                compiled_against.sort();
            }
            let metadata = self.members.by_id(owner_id)?;
            let reason = guard_reason.as_deref().unwrap_or_default();
            let target_kinds =
                if compiled_against.is_empty() { Vec::new() } else { declared_target_kinds(metadata)? };
            let (record, owned) = archive_guard_only_selection(
                self.members.policy_of(&guard_owner)?,
                &package_area(&manifest_directory(root, metadata)?)?,
                cell_environments,
                &archive_guard_lint_reason(reason, &guard_owner, &compiled_against),
                native_closure(owner_id, &self.members)?,
                &closure_directories(owner_id, &self.members)?,
                self.generation,
                &target_kinds,
            )?;
            package_records.push(record);
            cells.extend(owned);
            // The area's reason must not claim a source change it never saw.
            suite_ids.insert(owner_id.clone());
            reverse_ids.remove(owner_id);
        }

        for (owner_id, suites, triggered_paths) in &maintenance_owners {
            let name = self.members.name_of(owner_id)?;
            let metadata = self.members.by_id(owner_id)?;
            let area = package_area(&manifest_directory(root, metadata)?)?;
            let extra: &[&str] = if guard_joins_maintenance && guard_reason.is_some() && name == guard_owner {
                &[ARCHIVE_GUARD_SUITE]
            } else {
                &[]
            };
            let (record, owned) = maintenance_only_selection(
                self.members.policy_of(name)?,
                &area,
                cell_environments,
                suites,
                extra,
                &maintenance_only_reason(name, suites, triggered_paths),
                &closure_directories(owner_id, &self.members)?,
                self.generation,
            )?;
            package_records.push(record);
            cells.extend(owned);
            suite_ids.insert(owner_id.clone());
        }

        for (package_id, tests) in &narrowed {
            let name = self.members.name_of(package_id)?;
            let metadata = self.members.by_id(package_id)?;
            let selected = test_code_selection(
                self.members.policy_of(name)?,
                &package_area(&manifest_directory(root, metadata)?)?,
                &declared_target_kinds(metadata)?,
                cell_environments,
                tests,
                &test_code_reason(name, tests),
                native_closure(package_id, &self.members)?,
                &closure_directories(package_id, &self.members)?,
                self.generation,
            )?;
            add_test_code(selected, &mut package_records, &mut cells)?;
        }

        let input_reasons = select_test_inputs(&references, &mut package_records, &mut cells, &self.members, cell_environments, self.generation)?;
        reverse_ids.retain(|id| !input_reasons.contains_key(id));
        let mut reductions = Vec::new();
        for (package_id, tests) in &narrowed {
            let dependents = attributed_dependents(package_id)?;
            reductions.extend(self.reductions(package_id, tests, input_reasons.get(package_id), &dependents, cell_environments, &cells)?);
        }
        reductions.sort_by_cached_key(|reduction| cell_key(reduction).ok());
        Ok(Selection {
            files: files.to_vec(),
            package_records,
            cells,
            source_ids,
            suite_ids,
            input_ids: input_reasons.into_keys().collect(),
            test_code_ids: narrowed.into_keys().collect(),
            reductions,
            reverse_ids,
            full_scope,
            full_gates: full_scope && only.is_none(),
            inventory,
            guard_reason: if guard_owner_id.is_some() || guard_joins_maintenance { guard_reason } else { None },
        })
    }

    /// What narrowing `package_id` to `tests` took from its ordinary cells:
    /// each one absent from `cells`, and each one filtered there. A cell no
    /// environment would have executed loses nothing. `input` is why a changed
    /// test input also selected tests of the package.
    fn reductions(
        &self,
        package_id: &str,
        tests: &PackageTests,
        input: Option<&String>,
        dependents: &[String],
        environments: &[Object],
        cells: &[Object],
    ) -> Result<Vec<Object>> {
        let name = self.members.name_of(package_id)?;
        let metadata = self.members.by_id(package_id)?;
        let area = package_area(&manifest_directory(self.members.root, metadata)?)?;
        let kinds = declared_target_kinds(metadata)?;
        let record = self.members.policy_of(name)?;
        let ordinary = package_cells(record, &area, &kinds, environments, &Overlay::default(), dependents, self.generation)?;
        let mut reductions = Vec::new();
        for cell in ordinary.iter().filter(|cell| cell.str_of("execution") == Some("execute")) {
            let key = cell_key(cell)?;
            let gate = key.2.as_str();
            let held = cells.iter().find(|held| cell_key(held).is_ok_and(|held| held == key));
            let (state, reasons) = match held {
                Some(held) if held.contains("test_filter") => {
                    let read = input.filter(|_| gate == "L1" && key.1 == TEST_INPUT_ENVIRONMENT);
                    let changed = tests.tiers.get(gate).into_iter().flat_map(|tier| &tier.reasons);
                    ("filtered", changed.chain(read).cloned().collect())
                }
                // Its Cargo half is gone when only the checks are left.
                Some(held) if !held.get("companions_only").is_some_and(truthy) => continue,
                _ if cell.get("companions_only").is_some_and(truthy) && held.is_some() => continue,
                _ if gate == "check" => ("omitted", vec!["only test code changed, which no example, benchmark, or dependent compiles".to_owned()]),
                _ => ("omitted", vec![format!("no changed test code reaches the {gate} tier")]),
            };
            reductions.push(crate::obj! {
                "package" => name,
                "environment" => key.1.as_str(),
                "gate" => gate,
                "state" => state,
                "reasons" => strings(&reasons),
            });
        }
        Ok(reductions)
    }

    /// What the change's test-only code requires, for a request that may be
    /// narrowed to it: a pull request's complete comparison, in a plan that
    /// can say what it left out. `None` plans ordinary scope; the inner `Err`
    /// is ordinary scope for want of an answer another host may have.
    fn test_code(
        &mut self,
        inputs: &ScopeInputs,
        diagnostics: &mut Vec<String>,
    ) -> Result<std::result::Result<Option<TestCode>, Unavailable>> {
        let paths: BTreeSet<String> =
            inputs.files.iter().chain(&inputs.deleted).chain(&inputs.renamed_from).map(|path| normalized_path(path)).collect();
        let narrows = REFINED_PLAN_SCHEMA_VERSIONS.contains(&self.generation)
            && inputs.event.as_deref() == Some("pull_request")
            && !inputs.force_all
            && inputs.coverage_groups.is_none()
            && inputs.inventory_changes.is_none()
            && inputs.base != crate::NULL_OID
            && inputs.head != crate::NULL_OID
            && paths.iter().any(|path| path.ends_with(".rs"));
        if !narrows {
            return Ok(Ok(None));
        }
        let deadline = Instant::now() + self.tools.analysis_budget();
        let sides = [Some(inputs.base.as_str()), None].map(|base| self.tree(base, &inputs.head));
        let [base, head] = match [&*sides[0], &*sides[1]] {
            [Ok(base), Ok(head)] => [base, head],
            [Err(why), _] | [_, Err(why)] => return Ok(Err(Unavailable(why.clone()))),
        };
        if let Some(path) = unlisted_change(base, head, &paths) {
            diagnostics.push(format!(
                "test-only changes are not narrowed: {path} differs from the base and is not in the change list"
            ));
            return Ok(Ok(None));
        }
        let compiled = self.compiled(&paths, Some(&inputs.base));
        let changed = compiled.code.clone();
        let mut code = TestCode { test_only: changed.test_only, ordinary: changed.ordinary, narrowed: BTreeMap::new() };
        let analysis = Analysis { base, head, deadline };
        // Searching a package something else selects whole would answer
        // nothing.
        let mut source: Vec<String> = inputs.files.to_vec();
        let suppressed = suppressed_paths(&self.maintenance);
        source.retain(|path| {
            let path = normalized_path(path);
            !code.test_only.contains(&path) && !suppressed.contains(path.as_str())
        });
        let compared: Vec<String> = inputs.files.iter().chain(&inputs.renamed_from).cloned().collect();
        let recipes = self.recipe_changes(&compared, Some(&inputs.base))?;
        let pairs = self.members.packages.pairs();
        let mut selected: BTreeSet<String> = compiled.embeds.shipped.keys().cloned().collect();
        let owners = suite_owner_paths(&inputs.files, &pairs, &recipes.settled_owners)?;
        for (id, _) in source_paths_by_package(&source, self.members.root, &pairs)?.into_iter().chain(owners) {
            selected.insert(self.members.name_of(&id)?.to_owned());
        }
        for (package, files) in changed.tests {
            if selected.contains(&package) {
                continue;
            }
            if !self.policy_gates(&package)? {
                code.ordinary.insert(package, "test code changed".to_owned());
                continue;
            }
            match analysis.package(&package, &files, self.members.policy_of(&package)?)? {
                Ok(Decision::Tests(tests)) => {
                    diagnostics.push(format!("{package}: {}", test_code_reason(&package, &tests)));
                    diagnostics.extend(tests.notes.iter().map(|note| format!("{package}: {note}")));
                    code.narrowed.insert(package, tests);
                }
                Ok(Decision::Ordinary(why)) => {
                    code.ordinary.insert(package, why);
                }
                Err(unavailable) => return Ok(Err(unavailable)),
            }
        }
        diagnostics.extend(code.ordinary.iter().map(|(package, why)| format!("{package}: ordinary selection: {why}")));
        Ok(Ok(Some(code)))
    }
}

/// The selection reason of a package only test code selects.
fn test_code_reason(package: &str, tests: &PackageTests) -> String {
    if tests.tiers.is_empty() {
        return format!("only test code of {package} changed, and it reaches no test CI runs");
    }
    let tiers: Vec<String> = tests
        .tiers
        .iter()
        .map(|(tier, tests)| match &tests.selectors {
            Some(selectors) => format!("{} selected test(s) or binary(s) in {tier}", selectors.len()),
            None => {
                let why = tests.reasons.first().map_or("", String::as_str);
                format!("all of {tier}, because {}", why.strip_prefix(&format!("the whole {tier} tier: ")).unwrap_or(why))
            }
        })
        .collect();
    format!("only test code of {package} changed; runs {}", tiers.join(" and "))
}

/// Refuses the snapshot when a suite registration that applies to it is
/// unclaimed, claimed by another package, or claimed twice
/// ([`crate::policy::ownership_problems`]), rather than running a suite
/// twice, on the wrong owner's cells, or not at all.
fn check_suite_ownership(policy: &Object, workspace: &dyn Workspace) -> Result<()> {
    let ownership = crate::policy::ownership_problems(policy, workspace)?;
    if ownership.is_empty() {
        return Ok(());
    }
    Err(PlanError::Runtime(format!(
        "the suite registrations are not claimed as registered: {}; claim each one exactly once, in its owner's \
         [package.metadata.ci.tests] companion-suites",
        ownership.join("; ")
    )))
}

/// The maintenance registrations `policy` claims, each checked against the
/// snapshot it plans. A registration whose bound input is missing refuses
/// the plan rather than selecting nothing.
fn active_maintenance(policy: &Object, workspace: &dyn Workspace) -> Result<Vec<&'static MaintenanceSuite>> {
    let suites = crate::maintenance::active(policy);
    let mut problems = Vec::new();
    for suite in &suites {
        problems.extend(snapshot_problems(suite, workspace)?);
    }
    if !problems.is_empty() {
        return Err(PlanError::Runtime(format!(
            "the maintenance registrations do not match this snapshot: {}",
            problems.join("; ")
        )));
    }
    Ok(suites)
}

fn python_list(items: &[String]) -> String {
    let rendered: Vec<String> = items.iter().map(|item| repr_str(item)).collect();
    format!("[{}]", rendered.join(", "))
}

fn names_of(environments: &[Object]) -> Result<Vec<String>> {
    environments.iter().map(|entry| str_field(entry, "name").map(str::to_owned)).collect()
}

/// The canonical resolved plan for one event (`calculate_scope`).
///
/// `metadata` is the checkout's `cargo metadata`, `table` the environment
/// table, and `policy` the package CI policy by name. Each
/// `{package, environment, gate}` cell is selected, then projected against
/// `inputs`' evidence and constraints; a post-merge run's anchors add the
/// cells current policy requires beyond each diff and record each anchor
/// ([`apply_policy_delta`]). `diagnostics` receives what the reference
/// prints to stderr.
///
/// # Errors
///
/// The reference's runtime errors: an unknown generation, a release plan
/// given any other input, an unknown release package, anchors that do not
/// name exactly the scheduled environments, a matrix over
/// [`MATRIX_LIMIT`] gating packages, or a plan the validator refuses
/// (`the calculated plan is invalid: …`).
#[allow(clippy::too_many_arguments)]
pub fn calculate_scope(
    inputs: &ScopeInputs,
    today: PolicyDate,
    metadata: &Object,
    table: &[Object],
    policy: &Object,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    diagnostics: &mut Vec<String>,
) -> Result<ScopePlan> {
    let generation = inputs.plan_generation;
    if !READABLE_PLAN_SCHEMA_VERSIONS.contains(&generation) {
        let versions: Vec<String> = READABLE_PLAN_SCHEMA_VERSIONS.iter().map(u32::to_string).collect();
        return Err(PlanError::Runtime(format!(
            "the planner writes resolved plan versions [{}], not {generation}",
            versions.join(", ")
        )));
    }
    let packages = workspace_packages(metadata)?;
    let mut release_ids = BTreeSet::new();
    let mut ineligible: Vec<String> = Vec::new();
    if let Some(release_packages) = &inputs.release_packages {
        if !inputs.files.is_empty()
            || inputs.force_all
            || !inputs.deleted.is_empty()
            || !inputs.renamed_from.is_empty()
            || inputs.coverage_groups.is_some()
            || inputs.event.is_some()
            || inputs.all_environments
            || inputs.proven_event.is_some()
            || !inputs.accepted_cells.is_empty()
            || !inputs.accepted_environments.is_empty()
            || !inputs.prohibitions.is_empty()
            || !inputs.evidence_rejections.is_empty()
            || inputs.selected_environments.is_some()
        {
            return Err(PlanError::runtime(
                "a release-readiness plan selects its packages by name: it takes no diff, event, evidence, \
                 constraint, or anchor input",
            ));
        }
        let mut member_ids: BTreeMap<String, String> = BTreeMap::new();
        for (id, entry) in packages.iter() {
            member_ids.insert(entry.require_str("name")?.to_owned(), id.to_owned());
        }
        let unknown: Vec<String> = release_packages.iter().filter(|name| !member_ids.contains_key(*name)).cloned().collect();
        if !unknown.is_empty() {
            return Err(PlanError::Runtime(format!(
                "release packages name {}, which are not workspace members",
                python_list(&unknown)
            )));
        }
        release_ids = release_packages
            .iter()
            .filter(|name| inputs.release_eligible.contains(*name))
            .map(|name| member_ids[name].clone())
            .collect();
        ineligible = release_packages.iter().filter(|name| !inputs.release_eligible.contains(*name)).cloned().collect();
        ineligible.sort();
    }
    let graph: MemberGraph = member_dependency_graph(metadata, workspace, tools)?;
    if inputs.selected_environments.is_some() && inputs.coverage_groups.is_some() {
        return Err(PlanError::runtime("an explicit environment selection takes no coverage anchors"));
    }
    let mut schedule = schedule_environments(
        table,
        inputs.event.as_deref(),
        inputs.all_environments,
        inputs.proven_event.as_deref(),
        inputs.selected_environments.as_deref(),
    )?;
    let mut restored = [inputs.restored.as_slice(), &inputs.restored_lint].concat();
    restored.sort();
    if !restored.is_empty() {
        check_restored(inputs, &restored, &packages)?;
        restore_environment(&mut schedule, table, TEST_INPUT_ENVIRONMENT)?;
    }
    let cell_environments = schedule.scheduled;
    // Producers by demand: a scheduled archive-only guest keeps its producer
    // in the plan's table for builds and preflight, cell-less, listed once in
    // `producing_environments` rather than as deferred or proven.
    let producing = producing_environments(table, &cell_environments)?;
    let producing_names: BTreeSet<String> =
        producing.iter().map(|(entry, _)| str_field(entry, "name").map(str::to_owned)).collect::<Result<_>>()?;
    let not_producing = |entry: &Object| entry.str_of("name").is_none_or(|name| !producing_names.contains(name));
    let deferred_environments: Vec<Object> = schedule.deferred.into_iter().filter(not_producing).collect();
    let proven_environments: Vec<Object> = schedule.proven.into_iter().filter(not_producing).collect();
    let mut planned_names: BTreeSet<String> = names_of(&cell_environments)?.into_iter().collect();
    planned_names.extend(producing_names.iter().cloned());
    let environments: Vec<Object> =
        table.iter().filter(|entry| entry.str_of("name").is_some_and(|name| planned_names.contains(name))).cloned().collect();

    let mut include_slow = BTreeSet::new();
    for (name, record) in policy.iter() {
        if record.as_object().and_then(|record| record.get("l1_include_slow")).is_some_and(truthy) {
            include_slow.insert(name.to_string_lossy());
        }
    }
    check_suite_ownership(policy, workspace)?;
    let mut selector = Selector {
        workspace,
        members: Members::new(workspace.root(), &packages, &graph, policy)?,
        policy,
        release_ids: &release_ids,
        release_plan: inputs.release_packages.is_some(),
        generation,
        include_slow,
        source_inputs: declared_source_inputs(policy)?,
        searched: HashMap::new(),
        tools,
        head: Some(inputs.head.as_str()).filter(|head| *head != crate::NULL_OID),
        just_recipes: declared_just_recipes(policy)?,
        recipes: HashMap::new(),
        recipe_notes: BTreeSet::new(),
        recipes_unavailable: None,
        trees: HashMap::new(),
        compiled: HashMap::new(),
        routes_unavailable: None,
        unplaced: BTreeSet::new(),
        maintenance: active_maintenance(policy, workspace)?,
    };

    let by_name: BTreeMap<String, Object> = cell_environments
        .iter()
        .map(|entry| Ok((str_field(entry, "name")?.to_owned(), entry.clone())))
        .collect::<Result<_>>()?;
    let anchored = inputs.coverage_groups.is_some();
    let groups: Vec<Group> = match &inputs.coverage_groups {
        None => vec![Group {
            environments: names_of(&cell_environments)?,
            anchors: Object::new(),
            full: inputs.force_all,
            files: inputs.files.clone(),
            deleted: inputs.deleted.clone(),
            renamed_from: inputs.renamed_from.clone(),
            inventory: inputs.inventory_changes.clone(),
            packages: None,
            lint_only: BTreeSet::new(),
        }],
        Some(groups) => {
            let mut grouped: Vec<String> = groups.iter().flat_map(|group| group.environments.iter().cloned()).collect();
            grouped.sort();
            let scheduled: Vec<String> = by_name.keys().cloned().collect();
            if grouped != scheduled {
                return Err(PlanError::Runtime(format!(
                    "coverage anchors name {}, but this event schedules {}; every scheduled environment needs \
                     exactly one anchor",
                    python_list(&grouped),
                    python_list(&scheduled)
                )));
            }
            if restored.is_empty() { groups.clone() } else { with_restored_group(groups, &restored, &inputs.restored_lint) }
        }
    };
    let mut withheld = None;
    let test_code = match selector.test_code(inputs, diagnostics)? {
        Ok(code) => code,
        Err(Unavailable(why)) => {
            diagnostics.push(format!("test-only changes are not narrowed, and the selection is not shared: {why}"));
            withheld = Some(why);
            None
        }
    };
    let accepted = accepted_passes(&inputs.accepted_cells)?;
    let whole_environments = whole_environment_evidence(&inputs.accepted_environments);
    let overlay = Overlay {
        accepted: Some(&accepted),
        whole_environments: Some(&whole_environments),
        prohibitions: Some(&inputs.prohibitions),
    };
    // The reporting generation completes selection (an anchored run's
    // inherited and reopened cells included) before evidence or a constraint
    // touches a cell. The compatible generation projects each group's cells
    // as they are selected, so cells evidence satisfies are not counted among
    // an anchor's required cells.
    let select_first = is_reporting_generation(generation);
    let project = |mut selection: Selection| -> Result<Selection> {
        if !select_first {
            for cell in &mut selection.cells {
                project_cell(cell, &overlay, generation)?;
            }
        }
        Ok(selection)
    };
    let group_environments = |group: &Group| -> Vec<Object> {
        group.environments.iter().filter_map(|name| by_name.get(name).cloned()).collect()
    };

    let mut selections = Vec::with_capacity(groups.len());
    for group in &groups {
        let comparison = Comparison { test_code: test_code.as_ref(), ..Comparison::of(group, &inputs.base) };
        let selected = selector.select_group(comparison, &group_environments(group))?;
        selections.push(project(selected)?);
    }
    let mut coverage_anchors: Vec<Object> = Vec::new();
    let mut selection = if anchored { merge_selections(&selections)? } else { selections[0].clone() };
    if anchored {
        // Required-now: what a full-scope selection would execute for each
        // incremental group's environments, at this run's date and policy.
        for (group, chosen) in groups.iter().zip(&selections) {
            if group.full {
                // A restored group plans some packages; its environment still
                // requires every one.
                let whole = match group.packages {
                    None => None,
                    Some(_) => Some(selector.select_group(
                        Comparison { full: true, ..Comparison::default() },
                        &group_environments(group),
                    )?),
                };
                let chosen = whole.as_ref().unwrap_or(chosen);
                for name in &group.environments {
                    let entry = group
                        .anchors
                        .object_of(name)
                        .ok_or_else(|| PlanError::runtime(format!("KeyError: '{name}'")))?;
                    let mut row = anchor_row(entry)?;
                    row.insert("policy_delta", Json::Array(Vec::new()));
                    row.insert("inherited_cells", Json::Array(Vec::new()));
                    row.insert("reopened_cells", Json::Array(Vec::new()));
                    row.insert("required_cells", contract_cells(&required_contracts(chosen, name, workspace)?));
                    row.insert("inherited_probe", empty_probe());
                    coverage_anchors.push(row);
                }
                continue;
            }
            let everything = Comparison { full: true, ..Comparison::default() };
            let required = project(selector.select_group(everything, &group_environments(group))?)?;
            let mut blockers = |cells: &[Object], records: &[Object]| -> Result<(BTreeMap<_, String>, Object)> {
                let projection = inherited_candidates(cells, records, &environments, workspace, &inputs.head)?;
                let blocked = inherited_blockers(cells, &inputs.head, workspace, tools, &projection, diagnostics)?;
                Ok((blocked, projection))
            };
            apply_policy_delta(&mut selection, chosen, &required, group, &mut coverage_anchors, &mut blockers, workspace)?;
        }
    }
    // On the final selection, before the reporting generation projects any
    // cell; a single group is already consistent, so this changes nothing.
    let added = reconcile_selected_dependents(&mut selection, &by_name, &selector.members, generation)?;
    if !select_first {
        for (package, environment, gate) in &added {
            if let Some(cell) = selection.cells.iter_mut().find(|cell| {
                cell.str_of("package") == Some(package)
                    && cell.str_of("environment") == Some(environment)
                    && cell.str_of("gate") == Some(gate)
            }) {
                project_cell(cell, &overlay, generation)?;
            }
        }
    }
    // A cell is selected or inherited, never both: an added lint cell leaves
    // `inherited_cells`, and the probe certification compares with them.
    for entry in &mut coverage_anchors {
        let environment = str_field(entry, "environment")?.to_owned();
        let inherited: Vec<Json> = field(entry, "inherited_cells")?.as_array().unwrap_or_default().to_vec();
        let kept: Vec<Json> = inherited
            .iter()
            .filter(|cell| {
                let cell = cell.as_object();
                let part = |name: &str| cell.and_then(|cell| cell.str_of(name)).unwrap_or_default().to_owned();
                !added.contains(&(part("package"), environment.clone(), part("gate")))
            })
            .cloned()
            .collect();
        if kept.len() != inherited.len() {
            let keys: BTreeSet<(String, String)> = kept
                .iter()
                .filter_map(Json::as_object)
                .map(|cell| Ok((str_field(cell, "package")?.to_owned(), str_field(cell, "gate")?.to_owned())))
                .collect::<Result<_>>()?;
            let probe = field(entry, "inherited_probe")?
                .as_object()
                .cloned()
                .ok_or_else(|| PlanError::runtime("an anchor's 'inherited_probe' is not an object"))?;
            entry.insert("inherited_cells", Json::Array(kept));
            entry.insert("inherited_probe", inherited_probe(&probe, &keys)?);
        }
    }
    // From the final cells, so `selected` is what each cell actually runs.
    component_coverage(&mut coverage_anchors, &selection, workspace)?;

    let Selection {
        files,
        mut package_records,
        mut cells,
        source_ids,
        suite_ids,
        input_ids,
        test_code_ids,
        reductions,
        reverse_ids,
        full_scope,
        full_gates,
        inventory,
        ..
    } = selection;

    let mut reporting = Object::new();
    let mut reporting_only: Vec<Object> = Vec::new();
    if select_first {
        let mut required_cells = cells.clone();
        for cell in &mut cells {
            project_cell(cell, &overlay, generation)?;
        }
        let mut view: BTreeSet<String> = names_of(&environments)?.into_iter().collect();
        let deferred_names: BTreeSet<String> = names_of(&deferred_environments)?.into_iter().collect();
        if inputs.event.as_deref() == Some("pull_request") && !deferred_names.is_empty() && !anchored {
            // The same comparison over every environment the pull request
            // covers, deferred ones included. Only the deferred environments'
            // cells are read from it, and nothing narrows those: the merge
            // owes them whole.
            let group = &groups[0];
            let wide_environments: Vec<Object> = table
                .iter()
                .filter(|entry| {
                    entry.str_of("name").is_some_and(|name| by_name.contains_key(name) || deferred_names.contains(name))
                })
                .cloned()
                .collect();
            let wide = selector.select_group(Comparison { inventory: None, ..Comparison::of(group, &inputs.base) }, &wide_environments)?;
            let deferred_cells: Vec<Object> = wide
                .cells
                .iter()
                .filter(|cell| cell.str_of("environment").is_some_and(|name| deferred_names.contains(name)))
                .cloned()
                .collect();
            required_cells.extend(deferred_cells.iter().cloned());
            view.extend(deferred_names.iter().cloned());
            reporting_only = reporting_only_records(&package_records, &wide.package_records, &deferred_cells)?;
            let moved: BTreeSet<String> =
                reporting_only.iter().filter_map(|record| record.str_of("package").map(str::to_owned)).collect();
            package_records.retain(|record| record.str_of("package").is_none_or(|name| !moved.contains(name)));
            // A record's gates name every gate its requirements use,
            // deferred ones included.
            for record in &mut package_records {
                let package = str_field(record, "package")?.to_owned();
                let deferred: BTreeSet<&str> = deferred_cells
                    .iter()
                    .filter(|cell| cell.str_of("package") == Some(package.as_str()))
                    .filter_map(|cell| cell.str_of("gate"))
                    .collect();
                let held = string_list(record, "gates")?;
                if deferred.iter().any(|gate| !held.iter().any(|existing| existing == gate)) {
                    let gates: Vec<&str> = SCHEMA_GATES
                        .iter()
                        .copied()
                        .filter(|gate| held.iter().any(|existing| existing == gate) || deferred.contains(gate))
                        .collect();
                    record.insert("gates", strings(&gates));
                }
            }
        }
        let mut records: BTreeMap<String, &Object> = BTreeMap::new();
        for record in package_records.iter().chain(&reporting_only) {
            records.insert(str_field(record, "package")?.to_owned(), record);
        }
        let mut view_records: Vec<Object> =
            table.iter().filter(|entry| entry.str_of("name").is_some_and(|name| view.contains(name))).cloned().collect();
        view_records.sort_by(|left, right| left.str_of("name").cmp(&right.str_of("name")));
        let mut rows = Vec::with_capacity(required_cells.len());
        for cell in &required_cells {
            let package = str_field(cell, "package")?;
            let environment = str_field(cell, "environment")?;
            let record = records.get(package).ok_or_else(|| PlanError::runtime(format!("KeyError: '{package}'")))?;
            let host = view_records
                .iter()
                .find(|entry| entry.str_of("name") == Some(environment))
                .ok_or_else(|| PlanError::runtime(format!("KeyError: '{environment}'")))?;
            rows.push(requirement_row(cell, record, host)?);
        }
        rows.sort_by(|left, right| {
            let key = |row: &Object| ["package", "environment", "gate"].map(|name| row.str_of(name).unwrap_or_default().to_owned());
            key(left).cmp(&key(right))
        });
        let guards = fresh_output_guards(&required_cells[..cells.len()], &package_records, &environments)?;
        reporting.insert("reporting_environments", objects(view_records));
        reporting.insert("reporting_requirements", objects(rows));
        reporting.insert("fresh_output_guards", objects(guards));
    }

    let gating: Vec<Object> =
        package_records.iter().filter(|entry| entry.get("gates").is_some_and(truthy)).cloned().collect();
    if gating.len() > MATRIX_LIMIT {
        return Err(PlanError::Runtime(format!(
            "the plan gates {} packages, over GitHub's {MATRIX_LIMIT}-job matrix ceiling; the fan-out must be grouped",
            gating.len()
        )));
    }

    let refined = REFINED_PLAN_SCHEMA_VERSIONS.contains(&generation);
    let mut lint_suppliers = Vec::new();
    if refined && inputs.event.as_deref() == Some("pull_request") && inputs.release_packages.is_none() {
        let stated = state_native_lint(&mut cells, || selector.tree(None, &inputs.head))?;
        if let Some(why) = stated.unavailable {
            diagnostics.push(format!("no local lint stands for Linux's, and the selection is not shared: {why}"));
            withheld.get_or_insert(why);
        }
        if stated.any {
            lint_suppliers = table
                .iter()
                .filter(|entry| entry.str_of("name").is_some_and(|name| SUPPLIERS.iter().any(|(supplier, _)| *supplier == name)))
                .filter(|entry| !environments.iter().any(|planned| planned.str_of("name") == entry.str_of("name")))
                .cloned()
                .collect();
            lint_suppliers.sort_by(|left, right| left.str_of("name").cmp(&right.str_of("name")));
        }
    }

    // After every cell's execution is decided: a satisfied or gap cell
    // creates no consumer demand.
    let builds = derive_build_records(&mut cells, &package_records, &environments, workspace, &inputs.head)?;
    let outcomes = outcome_fields(&cells, &gating, full_scope, &environments, &inputs.evidence_rejections)?;

    // Area flags drive test-shaped specialized jobs, so they follow only
    // source changes (or an explicit full-scope request).
    let flagged_ids: BTreeSet<String> =
        if full_gates { packages.ids().map(str::to_owned).collect() } else { source_ids.clone() };
    let mut top_dirs = BTreeSet::new();
    for package_id in &flagged_ids {
        let directory = manifest_directory(workspace.root(), selector.members.by_id(package_id)?)?;
        if directory == "." {
            // `Path(".").parts[0]` in the reference.
            return Err(PlanError::runtime("IndexError: tuple index out of range"));
        }
        top_dirs.insert(directory.split('/').next().unwrap_or_default().to_owned());
    }
    let mut flags = Object::new();
    for directory in ["claudine", "darkmatter", "sniff", "playa"] {
        flags.insert(directory, top_dirs.contains(directory));
    }
    let area_drift = files.iter().any(|raw| {
        let normalized = raw.replace('\\', "/");
        let path = normalized.strip_prefix("./").unwrap_or(&normalized);
        AREA_DRIFT_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
            || AREA_DRIFT_PATHS.contains(&path)
            || path.rsplit('/').next() == Some(AREA_DRIFT_MANIFEST)
    });
    flags.insert("area_drift", area_drift);

    let name_set = |ids: &BTreeSet<String>| -> Result<BTreeSet<String>> {
        ids.iter().map(|id| selector.members.name_of(id).map(str::to_owned)).collect()
    };
    let sorted_names = |ids: &BTreeSet<String>| -> Result<Vec<String>> { Ok(name_set(ids)?.into_iter().collect()) };
    let full_scope_gates: Vec<&str> = if full_gates { GATES.to_vec() } else { Vec::new() };
    let areas = area_records(
        &package_records,
        full_scope,
        &name_set(&suite_ids)?,
        &name_set(&input_ids)?,
        &name_set(&test_code_ids)?,
        &name_set(&release_ids)?,
    )?;
    let skip_policy = applicable_skip_entries(&load_skip_policy(workspace, today)?, &cells)?;

    if refined {
        for record in &mut package_records {
            state_refined_inputs(record, workspace, tools, &inputs.head, diagnostics)?;
        }
    }

    let mut plan = Object::new();
    plan.insert("schema_version", Json::from(u64::from(generation)));
    plan.insert("base", inputs.base.as_str());
    plan.insert("head", inputs.head.as_str());
    plan.insert("change_class", field(&outcomes, "change_class")?.clone());
    plan.insert("change_inventory", inventory);
    plan.insert("full_scope", full_scope);
    plan.insert("full_scope_gates", strings(&full_scope_gates));
    plan.insert("areas", objects(areas));
    plan.insert("packages", objects(package_records.iter().chain(&reporting_only).cloned()));
    plan.insert("source_packages", strings(sorted_names(&source_ids)?));
    plan.insert("reverse_dependencies", strings(sorted_names(&reverse_ids)?));
    plan.insert("environments", objects(environments.iter().cloned()));
    plan.insert("cells", objects(cells.iter().cloned()));
    plan.insert("builds", objects(builds));
    plan.insert("accepted_evidence", field(&outcomes, "accepted_evidence")?.clone());
    plan.insert("skip_policy", skip_policy);
    for key in ["evidence_rejections", "policy_gaps", "prohibited_cells", "job_estimate", "preflight_os", "preflight_reason"] {
        plan.insert(key, field(&outcomes, key)?.clone());
    }
    plan.insert("flags", flags);
    if refined {
        // A prohibited cell runs nothing and names no filter, so the plan
        // cannot call it filtered. Only a local preview has constraints.
        let prohibited: BTreeSet<_> =
            cells.iter().filter(|cell| cell.str_of("state") == Some("prohibited")).filter_map(|cell| cell_key(cell).ok()).collect();
        let reductions: Vec<Object> = reductions
            .into_iter()
            .filter(|reduction| cell_key(reduction).is_ok_and(|key| !prohibited.contains(&key)))
            .collect();
        let reduced: BTreeSet<&str> = reductions
            .iter()
            .filter(|reduction| reduction.str_of("environment") == Some(TEST_INPUT_ENVIRONMENT))
            .filter_map(|reduction| reduction.str_of("package"))
            .collect();
        plan.insert("reduced_packages", strings(reduced));
        plan.insert("reductions", objects(reductions));
    }
    if !restored.is_empty() {
        plan.insert("restored", strings(&restored));
    }
    update(&mut plan, reporting);
    // Absent rather than empty: a plan resolved without an event is
    // byte-identical to one from before the field existed.
    if let Some(event) = &inputs.event {
        plan.insert("event", event.as_str());
    }
    // The earlier generations without reporting arrays do not carry it, so
    // their bytes are unchanged.
    if select_first || refined {
        plan.insert("rust_toolchain", rust_channel(workspace)?);
    }
    if !lint_suppliers.is_empty() {
        plan.insert("lint_suppliers", objects(lint_suppliers));
    }
    if !deferred_environments.is_empty() {
        plan.insert("deferred_environments", objects(deferred_environments));
    }
    if !proven_environments.is_empty() {
        plan.insert("proven_environments", objects(proven_environments));
    }
    if !producing.is_empty() {
        let mut listed = Vec::new();
        for (environment, guests) in &producing {
            listed.push(crate::obj! { "name" => str_field(environment, "name")?, "for" => strings(guests) });
        }
        plan.insert("producing_environments", objects(listed));
    }
    if !coverage_anchors.is_empty() {
        coverage_anchors.sort_by(|left, right| left.str_of("environment").cmp(&right.str_of("environment")));
        plan.insert("coverage_anchors", objects(coverage_anchors));
    }
    if inputs.release_packages.is_some() {
        // Only what no other field says: a table environment that owns no
        // cell cannot establish four-environment readiness, so it is named.
        let owned: BTreeSet<&str> = cells.iter().filter_map(|cell| cell.str_of("environment")).collect();
        let without: Vec<String> = names_of(&cell_environments)?.into_iter().filter(|name| !owned.contains(name.as_str())).collect();
        let ineligible: Vec<Json> = ineligible
            .iter()
            .map(|name| {
                Json::Object(crate::obj! {
                    "package" => name.as_str(),
                    "reason" => "not enabled for release in release-plz.toml",
                })
            })
            .collect();
        plan.insert(
            "release_scope",
            crate::obj! {
                "packages" => strings(sorted_names(&release_ids)?),
                "ineligible_packages" => ineligible,
                "environments_without_cells" => strings(&without),
            },
        );
    }
    let accounting = guard_owner_accounting(&plan)?;
    update(&mut plan, accounting);
    let rows = attach_rows(&plan)?;
    plan.insert("rows", rows);
    let document = Json::Object(plan);
    if let Some(problem) = validate_resolved_plan(&document, today, false).into_iter().next() {
        return Err(PlanError::Runtime(format!("the calculated plan is invalid: {problem}")));
    }
    let Json::Object(plan) = document else { unreachable!("built as an object") };
    diagnostics.extend(selector.recipe_notes);
    diagnostics.extend(selector.unplaced);
    if let Some(why) = selector.routes_unavailable {
        diagnostics.push(format!("not every package that compiles a changed file is known, and the selection is not shared: {why}"));
        withheld.get_or_insert(why);
    }
    if let Some(why) = selector.recipes_unavailable {
        diagnostics.push(format!("changed Just files are not compared, and the selection is not shared: {why}"));
        withheld.get_or_insert(why);
    }
    Ok(ScopePlan { plan, withheld })
}

/// Refuses restored-package lists this request cannot plan. `restored` is both
/// lists of `inputs`, sorted.
fn check_restored(inputs: &ScopeInputs, restored: &[String], packages: &Packages) -> Result<()> {
    if !REFINED_PLAN_SCHEMA_VERSIONS.contains(&inputs.plan_generation) {
        return Err(PlanError::Runtime(format!(
            "resolved plan version {} cannot record restored packages",
            inputs.plan_generation
        )));
    }
    if inputs.proven_event.is_none() || inputs.coverage_groups.is_none() {
        return Err(PlanError::runtime(
            "restored packages are planned beside a proven event, in a plan whose environments have their own anchors",
        ));
    }
    if let Some(pair) = restored.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(PlanError::Runtime(format!(
            "restored packages name {} both for all of its Linux work and for its lint alone",
            repr_str(&pair[0])
        )));
    }
    let names: BTreeSet<&str> = packages.iter().filter_map(|(_, package)| package.str_of("name")).collect();
    let unknown: Vec<String> = restored.iter().filter(|name| !names.contains(name.as_str())).cloned().collect();
    if unknown.is_empty() {
        return Ok(());
    }
    Err(PlanError::Runtime(format!("restored packages name {}, which are not workspace members", python_list(&unknown))))
}

/// `groups` with the restored environment in a group of its own that plans
/// only `restored`, and of the packages in `lint_only` only the lint. It comes
/// last: a merged package record keeps the tiers of the first group that has
/// the package, and a lint-only record has none.
fn with_restored_group(groups: &[Group], restored: &[String], lint_only: &[String]) -> Vec<Group> {
    let mut split = Vec::with_capacity(groups.len() + 1);
    for group in groups {
        let (mine, rest): (Vec<String>, Vec<String>) =
            group.environments.iter().cloned().partition(|name| name == TEST_INPUT_ENVIRONMENT);
        if !rest.is_empty() {
            split.push(Group { environments: rest, ..group.clone() });
        }
        if !mine.is_empty() {
            split.push(Group { environments: mine, packages: Some(restored.iter().cloned().collect()), lint_only: lint_only.iter().cloned().collect(), ..group.clone() });
        }
    }
    split.sort_by_key(|group| group.packages.is_some());
    split
}

/// What [`state_native_lint`] did.
struct NativeLint {
    /// Some cell carries verdicts.
    any: bool,
    /// Why every verdict is a refusal, when the head's files cannot be read.
    unavailable: Option<String>,
}

/// Writes `native_lint` on every Linux lint cell that runs Clippy: whether
/// each [`SUPPLIERS`] environment's local lint of the package stands for it,
/// and why not. A plan states no accident of the host that made it, so why
/// the files cannot be read is returned rather than written.
fn state_native_lint(cells: &mut [Object], head: impl FnOnce() -> Side) -> Result<NativeLint> {
    let lints: Vec<&mut Object> = cells
        .iter_mut()
        .filter(|cell| cell.str_of("gate") == Some("lint") && cell.str_of("environment") == Some(LINT_ENVIRONMENT))
        .filter(|cell| !cell.get("companions_only").is_some_and(truthy))
        .collect();
    if lints.is_empty() {
        return Ok(NativeLint { any: false, unavailable: None });
    }
    let head = head();
    let (tree, unavailable) = match &*head {
        Ok(tree) => (Some(tree), None),
        Err(why) => (None, Some(why.clone())),
    };
    let mut portability = tree.map(Portability::new);
    for cell in lints {
        let package = str_field(cell, "package")?.to_owned();
        let mut verdicts = Object::new();
        for (supplier, _) in SUPPLIERS {
            let verdict = match portability.as_mut() {
                Some(portability) => portability.verdict(&package, supplier)?,
                None => Verdict::Refused("the head's files were not available to compare".to_owned()),
            };
            verdicts.insert(supplier, match verdict {
                Verdict::Eligible => crate::obj! { "state" => "eligible" },
                Verdict::Refused(reason) => crate::obj! { "state" => "refused", "reason" => reason },
            });
        }
        cell.insert("native_lint", verdicts);
    }
    Ok(NativeLint { any: true, unavailable })
}

/// Writes `input_exclusions` and `input_additions` on a package record: what
/// the identity of its cells leaves out of, and adds to, `input_paths` at
/// `head`. Neither is written when `head` cannot be read well enough to say;
/// readers recompute the refinement and only compare it with these.
fn state_refined_inputs(
    record: &mut Object,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    head: &str,
    diagnostics: &mut Vec<String>,
) -> Result<()> {
    let package = str_field(record, "package")?.to_owned();
    let paths = record.strings_of("input_paths").unwrap_or_default();
    if paths.is_empty() {
        return Ok(());
    }
    match tools.refined_inputs(workspace.root(), head, &package, &paths) {
        Ok(Some(refinement)) => {
            record.insert("input_exclusions", strings(&refinement.exclusions));
            record.insert("input_additions", strings(&refinement.additions));
        }
        Ok(None) => {}
        Err(error) => diagnostics.push(format!("the gate inputs of {package} are not refined: {error}")),
    }
    Ok(())
}

fn objects(items: impl IntoIterator<Item = Object>) -> Json {
    Json::Array(items.into_iter().map(Json::Object).collect())
}

/// An anchor row's `inherited_probe` when nothing is inherited.
pub(crate) fn empty_probe() -> Object {
    crate::obj! {
        "packages" => Json::Array(Vec::new()),
        "cells" => Json::Array(Vec::new()),
        "builds" => Json::Array(Vec::new()),
    }
}
