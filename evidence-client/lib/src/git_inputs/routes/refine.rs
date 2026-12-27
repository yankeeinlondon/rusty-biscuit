//! Which files a package's gate-input identity leaves out of, and adds to,
//! its declared input paths.

use std::collections::{BTreeMap, BTreeSet};

use super::index::{Classification, RouteIndex, is_under};

/// The difference between a package's `input_paths` and what its cells
/// compile.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Refinement {
    /// Source files under a dependency's directory that only that
    /// dependency's own tests compile. Sorted.
    pub exclusions: Vec<String>,
    /// Files outside every input path that the package, or a shipped build of
    /// a dependency, compiles. Sorted.
    pub additions: Vec<String>,
}

impl RouteIndex {
    /// Refine `input_paths`, the manifest directories of `package`'s build
    /// closure. `None` when a manifest leaves the workspace's packages or
    /// `package`'s own declarations in doubt: nothing may be left out then.
    ///
    /// A file is left out only when no build of `package` could notice it
    /// change. Everything the index is unsure about stays in.
    pub fn refine(&self, package: &str, input_paths: &[String]) -> Option<Refinement> {
        if self.workspace_problem.is_some() {
            return None;
        }
        let member = self.packages.get(package).filter(|member| member.problem.is_none())?;
        let source_inputs = member.source_inputs.as_ref()?;
        let covered =
            |path: &str| input_paths.iter().any(|input| path == input || (!input.is_empty() && is_under(path, input)));
        let closure: BTreeSet<&str> = self
            .packages
            .iter()
            .filter(|(_, member)| input_paths.contains(&member.directory))
            .map(|(name, _)| name.as_str())
            .collect();
        let settled = self.settled_owners();
        let mut refinement = Refinement::default();
        for path in self.files().filter(|path| !self.absent.contains(*path)) {
            let shipped_by = |name: &str| {
                self.routes(path)
                    .iter()
                    .any(|route| self.targets()[route.target].package == name && !self.is_test_route(route))
            };
            if !covered(path) {
                let compiled = self.consumers(path).contains(package) || closure.iter().any(|name| shipped_by(name));
                if compiled {
                    refinement.additions.push(path.to_owned());
                }
                continue;
            }
            let only_tests = self.routes(path).iter().all(|route| self.is_test_route(route));
            let excluded = only_tests
                && path.ends_with(".rs")
                && !is_under(path, &member.directory)
                && !self.embedded.contains(path)
                && !source_inputs.iter().any(|input| input == path)
                && self.owner(path).is_some_and(|owner| settled.contains(owner) && self.consumers(path).contains(owner))
                && self.classify(package, path) == Classification::NotCompiled;
            if excluded {
                refinement.exclusions.push(path.to_owned());
            }
        }
        Some(refinement)
    }

    /// The packages whose shipped routes are all known. What a package's own
    /// tests compile beyond the index is no concern of its dependents: they
    /// never build those tests.
    fn settled_owners(&self) -> BTreeSet<&str> {
        let mut settled: BTreeMap<&str, bool> =
            self.packages.iter().map(|(name, member)| (name.as_str(), member.problem.is_none())).collect();
        for target in self.targets() {
            if target.incomplete.iter().any(|incomplete| !incomplete.test_only) {
                settled.insert(&target.package, false);
            }
        }
        settled.into_iter().filter_map(|(name, settled)| settled.then_some(name)).collect()
    }

    /// The package whose directory most closely contains `path`.
    pub fn owner(&self, path: &str) -> Option<&str> {
        self.packages
            .iter()
            .filter(|(_, member)| is_under(path, &member.directory))
            .max_by_key(|(_, member)| member.directory.len())
            .map(|(name, _)| name.as_str())
    }
}
