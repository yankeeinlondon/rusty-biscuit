//! The tests a pull request's change to shipped code reaches, reported beside
//! its plan so they can be compared with the failures of the full run.
//!
//! Nothing here takes part in selection: the document is written for
//! `ci-rollup summarize`, and the plan neither carries nor mentions it. See
//! "Candidate selections" in `ci-planner/docs/operations.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use evidence_client::git_inputs::routes::{FileUse, IndexedTarget, TargetKind};
use evidence_client::plan_contract::canonical_plan;
use evidence_client::plan_contract::selectors::{Selector, TEST_FILTER_LIMIT, fitted};

use super::{Affected, Analysis, Chosen, Compiled, DEPTH, TIERS, Tiers, Unavailable, listed};
use crate::doc::{Json, Object, ObjectExt, canonical, identity, strings};
use crate::error::Result;
use crate::host::{Revision, SourceTree, Tools};
use crate::inputs::{is_package_source_path, normalized_path};
use crate::request::SelectRequest;
use crate::selection::changes::{TestTargets, binary_id, unlisted_change};

/// How long the search may take over every package, reading the two sides
/// included. Separate from [`crate::host::ANALYSIS_BUDGET`].
pub const CANDIDATE_BUDGET: Duration = Duration::from_secs(120);

pub const CANDIDATE_KIND: &str = "candidate-selection";
/// The document generation written here and read by `ci-rollup`.
pub const CANDIDATE_VERSION: u64 = 1;

/// The canonical text of the document describing `plan`, which must be what
/// `request` resolved to, before or after evidence was applied to it.
///
/// Whatever keeps a package from being analyzed becomes its `unavailable`
/// reason, so this never fails.
pub fn candidate_selection(request: &SelectRequest, plan: &Object, root: &Path, tools: &dyn Tools, budget: Duration) -> String {
    let deadline = Instant::now() + budget;
    let shipped = plan.strings_of("source_packages").unwrap_or_default();
    let changed: BTreeSet<String> =
        request.files.iter().chain(&request.deleted).chain(&request.renamed_from).map(|path| normalized_path(path)).collect();
    let packages = if shipped.is_empty() {
        Vec::new()
    } else {
        match sides(request, &changed, root, tools) {
            Ok((base, head)) => {
                let analysis = Analysis { base: &base, head: &head, deadline };
                shipped.iter().map(|package| described(&analysis, plan, package, &changed)).collect()
            }
            Err(Unavailable(why)) => shipped.iter().map(|package| unavailable(package, &why)).collect(),
        }
    };
    canonical(&Json::Object(crate::obj! {
        "kind" => CANDIDATE_KIND,
        "schema_version" => Json::uint(CANDIDATE_VERSION),
        "plan_sha256" => identity(&canonical_plan(&Json::Object(plan.clone()))),
        "head" => request.head.as_str(),
        "search_depth" => Json::uint(DEPTH.get() as u64),
        "packages" => Json::Array(packages),
    }))
}

/// The base's and the head's files, for a request whose list of changes is
/// complete.
fn sides(
    request: &SelectRequest,
    changed: &BTreeSet<String>,
    root: &Path,
    tools: &dyn Tools,
) -> std::result::Result<(SourceTree, SourceTree), Unavailable> {
    // Only a pull request would ever run fewer tests for a shipped change:
    // what merges is tested in full.
    if request.event.as_deref() != Some("pull_request") || request.all {
        return Err(Unavailable("only the change of a pull request is searched".to_owned()));
    }
    let side = |name: &str, revision| match tools.source_tree(root, revision) {
        Ok(Some(tree)) => Ok(tree),
        Ok(None) => Err(Unavailable(format!("the {name}'s files are not all available"))),
        Err(error) => Err(Unavailable(format!("the {name}'s files cannot be read: {error}"))),
    };
    let base = side("base", Revision::Commit(&request.base))?;
    let head = side("head", Revision::Checkout(&request.head))?;
    match unlisted_change(&base, &head, changed) {
        Some(path) => Err(Unavailable(format!("{path} differs from the base and is not in the change list"))),
        None => Ok((base, head)),
    }
}

fn unavailable(package: &str, why: &str) -> Json {
    Json::Object(crate::obj! { "package" => package, "unavailable" => why })
}

fn described(analysis: &Analysis<'_>, plan: &Object, package: &str, changed: &BTreeSet<String>) -> Json {
    let record = plan
        .array_of("packages")
        .unwrap_or_default()
        .iter()
        .filter_map(Json::as_object)
        .find(|record| record.str_of("package") == Some(package));
    let Some(record) = record else { return unavailable(package, "the plan has no record of the package") };
    match analysis.shipped(package, changed, record) {
        Ok(Ok(found)) => found.into_json(package, plan),
        Ok(Err(Unavailable(why))) => unavailable(package, &why),
        Err(error) => unavailable(package, &format!("the plan's record of the package cannot be used: {error}")),
    }
}

/// What the changes of one shipped package reach.
struct Candidates {
    /// Every test binary CI builds for the package.
    binaries: BTreeSet<String>,
    limits: BTreeSet<String>,
    named: BTreeMap<&'static str, BTreeSet<Selector>>,
    chosen: BTreeMap<&'static str, Chosen>,
}

impl Candidates {
    fn into_json(mut self, package: &str, plan: &Object) -> Json {
        let mut environments: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for cell in plan.array_of("cells").unwrap_or_default().iter().filter_map(Json::as_object) {
            if let (Some(gate), Some(environment), true) =
                (cell.str_of("gate"), cell.str_of("environment"), cell.str_of("package") == Some(package))
            {
                environments.entry(gate).or_default().insert(environment);
            }
        }
        let tiers: Vec<Json> = TIERS
            .iter()
            .filter_map(|tier| Some((*tier, environments.get(tier)?)))
            .map(|(tier, environments)| self.tier(tier, environments))
            .collect();
        Json::Object(crate::obj! {
            "package" => package,
            "binaries" => strings(&self.binaries),
            "search_limits" => strings(listed(self.limits)),
            "tiers" => Json::Array(tiers),
        })
    }

    fn tier(&mut self, tier: &'static str, environments: &BTreeSet<&str>) -> Json {
        let named = self.named.remove(tier).unwrap_or_default();
        let mut chosen = self.chosen.remove(tier).unwrap_or_default();
        let selection = if chosen.whole { None } else { fitted(chosen.selectors) };
        if selection.is_none() && !chosen.whole {
            chosen.reasons.insert(format!("the whole {tier} tier: a {TEST_FILTER_LIMIT}-byte filter cannot name the tests"));
        }
        let selectors = |selectors: &mut dyn Iterator<Item = Selector>| Json::Array(selectors.map(|one| one.to_json()).collect());
        Json::Object(crate::obj! {
            "gate" => tier,
            "environments" => strings(environments),
            "candidates" => selectors(&mut named.into_iter()),
            "whole_tier" => selection.is_none(),
            "selection" => selectors(&mut selection.unwrap_or_default().into_iter()),
            "reasons" => strings(listed(chosen.reasons)),
        })
    }
}

/// How `package` uses one changed file.
enum Changed {
    /// Only its tests compile it, in these targets.
    Tests(TestTargets),
    /// A build other than a test build compiles it, or may.
    Shipped,
}

impl Analysis<'_> {
    /// What the changes to `package` reach, by the rules [`Self::package`]
    /// applies to test code. They differ in what an edit the search cannot
    /// account for widens to: any test may depend on shipped code, so it
    /// selects the package's tiers whole.
    fn shipped(
        &self,
        package: &str,
        changed: &BTreeSet<String>,
        policy: &Object,
    ) -> Result<std::result::Result<Candidates, Unavailable>> {
        let mut tests: BTreeMap<&str, Vec<Compiled>> = BTreeMap::new();
        let mut shipped: Vec<&String> = Vec::new();
        let mut unsearchable: Vec<String> = Vec::new();
        for path in changed {
            let Some(used) = self.used(package, path) else { continue };
            if !path.ends_with(".rs") {
                unsearchable.push(format!("{path} changed, and only Rust code is searched"));
                continue;
            }
            match used {
                Changed::Shipped => shipped.push(path),
                Changed::Tests(targets) => match self.compiled(package, &targets) {
                    Ok(binaries) => drop(tests.insert(path, binaries)),
                    Err(gone) => unsearchable.push(format!("{path} was compiled by {gone}, which is gone")),
                },
            }
        }
        if shipped.is_empty() && unsearchable.is_empty() {
            unsearchable.push("what changed in the package's shipped code is not known".to_owned());
        }
        let paths = tests.keys().map(|path| (*path).to_owned()).chain(shipped.iter().map(|path| (*path).clone()));
        let report = match self.search(package, &paths.collect::<Vec<String>>()) {
            Ok(report) => report,
            Err(unavailable) => return Ok(Err(unavailable)),
        };
        let mut tiers = Tiers::new(self.head, package, policy, &report)?;
        self.join(&mut tiers, &tests, &report);
        unsearchable.iter().for_each(|why| tiers.whole(why));
        for path in shipped {
            let compiling = self.test_binaries(package, |at| self.head.routes().routes(path).iter().any(|route| route.target == at));
            let compiling: Vec<&str> = compiling.iter().map(String::as_str).collect();
            let affected = Affected::Package(&compiling);
            match self.unsearched(package, path, &report) {
                Some(why) => tiers.widen(&affected, &why),
                None => tiers.file(path, &affected, &report.changes),
            }
        }
        let errors = report.errors.iter().map(|error| format!("{}: {}", error.path, error.reason));
        Ok(Ok(Candidates {
            binaries: self.test_binaries(package, |_| true),
            limits: self.search_limits(package, &report).chain(errors).collect(),
            named: tiers.named,
            chosen: tiers.chosen,
        }))
    }

    /// How `package` uses the changed file at `path`, whichever side has it;
    /// `None` when a change to it does not concern the package's builds.
    fn used(&self, package: &str, path: &str) -> Option<Changed> {
        let mut targets = TestTargets::default();
        let mut owned = false;
        for (tree, uses) in [(self.base, &mut targets.base), (self.head, &mut targets.head)] {
            if !tree.is_file(path) {
                continue;
            }
            owned |= tree.routes().owner(path) == Some(package);
            match tree.routes().file_use(package, path) {
                FileUse::Shipped => return Some(Changed::Shipped),
                // Only a file of its own is taken for one it may compile.
                FileUse::Unknown(_) if owned && is_package_source_path(path) => return Some(Changed::Shipped),
                FileUse::Unknown(_) | FileUse::NotCompiled => {}
                FileUse::Tests(found) => *uses = found,
            }
        }
        if !targets.base.is_empty() || !targets.head.is_empty() {
            return Some(Changed::Tests(targets));
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        let builds = matches!(name, "Cargo.toml" | "Cargo.lock") && (owned || name == path);
        (builds || owned && is_package_source_path(path)).then_some(Changed::Shipped)
    }

    /// The test binaries CI builds of `package`'s head targets, for the target
    /// indexes `wanted` admits.
    fn test_binaries(&self, package: &str, wanted: impl Fn(usize) -> bool) -> BTreeSet<String> {
        let tested = |target: &IndexedTarget| {
            matches!(target.kind, TargetKind::Lib | TargetKind::ProcMacro | TargetKind::Bin | TargetKind::Test)
                && !target.disabled_in_ci
                && target.package == package
        };
        let targets = self.head.routes().targets().iter().enumerate();
        targets.filter(|(at, target)| tested(target) && wanted(*at)).map(|(_, target)| binary_id(target)).collect()
    }
}
