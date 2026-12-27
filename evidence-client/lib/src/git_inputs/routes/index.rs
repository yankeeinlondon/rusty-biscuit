//! Every route from a Cargo target to a file, and what the routes say about
//! the file.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use super::facts::{Declaration, FileFacts, Inline, Place, What, read};
use super::manifest::{TargetKind, Workspace};
use super::tree::{FileKind, GitTreeView, join, parent};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;

/// Why a target may compile files the index does not list.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Incomplete {
    pub path: String,
    /// 1-based; 0 when the whole file is meant.
    pub line: usize,
    pub reason: String,
    /// Only a test build compiles what the reason hides, so no shipped route
    /// is missing because of it.
    pub test_only: bool,
    /// What the reason hides is only text the target embeds, from a file
    /// whose path, after a leading `/`, ends with this. `None` when it may
    /// hide source.
    pub embeds: Option<String>,
    /// The reason is written in a macro's arguments or body, so the target
    /// has it only if that macro is called and compiles it.
    pub in_macro: bool,
}

impl Incomplete {
    /// Whether the file at `path` may be what the reason hides.
    fn may_hide(&self, path: &str) -> bool {
        self.embeds.as_ref().is_none_or(|ending| format!("/{path}").ends_with(ending.as_str()))
    }

    /// Whether the written path singles out files like the one at `path`,
    /// rather than leaving every file possible.
    fn names(&self, path: &str) -> bool {
        self.embeds.as_ref().is_some_and(|ending| !ending.is_empty()) && self.may_hide(path)
    }
}

impl fmt::Display for Incomplete {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            0 => write!(f, "{}: {}", self.path, self.reason),
            line => write!(f, "{}:{line}: {}", self.path, self.reason),
        }
    }
}

/// One target of one workspace package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedTarget {
    pub package: String,
    pub kind: TargetKind,
    pub name: String,
    pub root: String,
    /// No CI tier enables what the target requires, so it creates no test
    /// requirement of its own.
    pub disabled_in_ci: bool,
    /// Sorted; empty when every route of the target is known.
    pub incomplete: Vec<Incomplete>,
}

/// One way a target compiles a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Route {
    /// An index into [`RouteIndex::targets`].
    pub target: usize,
    /// `a::b`; empty in the crate root.
    pub module: String,
    /// The `cfg` predicate on the route that only a test build satisfies.
    pub requires_test: Option<String>,
}

/// What a file is to one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Classification {
    /// A build other than a test build compiles it.
    Shipped,
    /// Only test builds compile it, and every target's routes are known.
    TestOnly,
    /// No target of the package compiles it.
    NotCompiled,
    /// The package may compile it in a way the index does not know.
    Unknown(String),
}

/// What builds of one package use a file for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileUse {
    /// A build other than a test build compiles it.
    Shipped,
    /// A build other than a test build may compile it, for this reason.
    Unknown(String),
    /// Only test builds compile it, in these targets.
    Tests(Vec<TestUse>),
    /// No target of the package compiles it.
    NotCompiled,
}

/// One target whose test build compiles a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestUse {
    /// An index into [`RouteIndex::targets`].
    pub target: usize,
    /// Set when the target may also use the file in a way the index does not
    /// know, so that only every test of the target covers a change to it.
    pub unresolved: Option<String>,
}

/// Which workspace targets compile which files at one commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RouteIndex {
    targets: Vec<IndexedTarget>,
    /// Sorted routes by file.
    routes: BTreeMap<String, Vec<Route>>,
    /// Files some target compiles as Rust source.
    sources: BTreeSet<String>,
    /// Files some target embeds without following them as source.
    pub(super) embedded: BTreeSet<String>,
    /// Files a route names that the commit does not have.
    pub(super) absent: BTreeSet<String>,
    pub(super) packages: BTreeMap<String, Member>,
    pub(super) workspace_problem: Option<String>,
    missing: BTreeSet<ObjectId>,
}

/// What the index keeps of a workspace member's manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Member {
    pub(super) directory: String,
    /// The manifest's first problem.
    pub(super) problem: Option<String>,
    pub(super) source_inputs: Option<Vec<String>>,
}

type FactsCache = Mutex<HashMap<ObjectId, Arc<FileFacts>>>;

/// Facts depend only on a blob's bytes, so indexing a second commit reads
/// only the files that differ.
fn facts_cache() -> &'static FactsCache {
    static CACHE: OnceLock<FactsCache> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// A Rust file to follow, and how its route got there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Visit {
    target: usize,
    path: String,
    module: String,
    requires_test: Option<String>,
    /// Where the file's child modules are looked up: its own directory for a
    /// crate root, a `mod.rs`, a `#[path]` file, and an included one, or the
    /// directory named after it.
    children: String,
    /// Loaded by `include!`, so its macros can be called from the file that
    /// includes it.
    included: bool,
}

/// The files a route passes through, innermost first.
struct Step {
    path: String,
    from: Option<Arc<Step>>,
}

fn passes_through(step: &Arc<Step>, path: &str) -> bool {
    std::iter::successors(Some(step), |step| step.from.as_ref()).any(|step| step.path == path)
}

impl RouteIndex {
    /// Index every member of the workspace at `tree`'s commit. The inner
    /// `Err` names a manifest the repository does not have; a source file it
    /// does not have makes the targets that compile it incomplete and is
    /// listed by [`Self::missing_objects`].
    ///
    /// # Errors
    ///
    /// Only when Git itself cannot answer.
    pub async fn build(tree: &GitTreeView<'_>) -> Result<Result<Self, ObjectId>, EvidenceError> {
        let workspace = match Workspace::load(tree).await? {
            Ok(workspace) => workspace,
            Err(id) => return Ok(Err(id)),
        };
        let mut index =
            Self { workspace_problem: workspace.problems.first().cloned(), ..Self::default() };
        let mut directories = Vec::new();
        let mut frontier: Vec<(Visit, Option<Arc<Step>>)> = Vec::new();
        for package in workspace.packages.values() {
            index.packages.insert(
                package.name.clone(),
                Member {
                    directory: package.directory.clone(),
                    problem: package.problems.first().cloned(),
                    source_inputs: package.source_inputs.clone(),
                },
            );
            for target in &package.targets {
                let visit = Visit {
                    target: index.targets.len(),
                    path: target.root.clone(),
                    module: String::new(),
                    requires_test: None,
                    children: parent(&target.root).to_owned(),
                    included: false,
                };
                frontier.push((visit, None));
                directories.push(package.directory.clone());
                index.targets.push(IndexedTarget {
                    package: package.name.clone(),
                    kind: target.kind,
                    name: target.name.clone(),
                    root: target.root.clone(),
                    disabled_in_ci: package.disabled_in_ci(target),
                    incomplete: Vec::new(),
                });
            }
        }

        let mut routes: BTreeMap<String, BTreeSet<Route>> = BTreeMap::new();
        let mut seen: HashSet<Visit> = HashSet::new();
        while !frontier.is_empty() {
            let facts = index.facts(tree, &frontier).await?;
            let mut next = Vec::new();
            for (mut visit, from) in std::mem::take(&mut frontier) {
                let id = tree.file(&visit.path).filter(|file| file.kind == FileKind::File).map(|file| &file.id);
                let Some(facts) = id.and_then(|id| facts.get(id)) else {
                    routes.entry(visit.path.clone()).or_default().insert(visit.route());
                    if tree.file(&visit.path).is_none() {
                        index.absent.insert(visit.path.clone());
                    }
                    let reason = match id {
                        Some(_) => "the repository does not have this file's contents",
                        None if tree.crosses_symlink(&visit.path) => "a symlink",
                        None => "no such file at this commit",
                    };
                    index.incomplete(&visit, 0, None, reason, None, false);
                    continue;
                };
                if visit.requires_test.is_none() {
                    visit.requires_test.clone_from(&facts.test);
                }
                routes.entry(visit.path.clone()).or_default().insert(visit.route());
                index.sources.insert(visit.path.clone());
                let step = Arc::new(Step { path: visit.path.clone(), from });
                for obstacle in &facts.obstacles {
                    index.incomplete(&visit, obstacle.line, obstacle.test.as_ref(), &obstacle.reason, obstacle.embeds.clone(), obstacle.in_macro);
                }
                for declaration in &facts.declarations {
                    let found = match follow(tree, &directories[visit.target], &visit, declaration) {
                        Ok(found) => found,
                        Err(reason) => {
                            index.incomplete(&visit, declaration.line, declaration.test.as_ref(), &reason, None, declaration.in_macro);
                            continue;
                        }
                    };
                    match found {
                        Found::Data(path, route) => {
                            index.embedded.insert(path.clone());
                            routes.entry(path).or_default().insert(route);
                        }
                        Found::Source(child) if passes_through(&step, &child.path) => {
                            let reason = "a file that includes itself";
                            index.incomplete(&visit, declaration.line, declaration.test.as_ref(), reason, None, declaration.in_macro);
                        }
                        Found::Source(child) => {
                            if seen.insert(child.clone()) {
                                next.push((child, Some(Arc::clone(&step))));
                            }
                        }
                    }
                }
            }
            frontier = next;
        }
        for target in &mut index.targets {
            target.incomplete.sort();
            target.incomplete.dedup();
        }
        index.routes = routes.into_iter().map(|(path, routes)| (path, routes.into_iter().collect())).collect();
        Ok(Ok(index))
    }

    /// The facts of every file in `frontier`; an unavailable one is absent.
    async fn facts(
        &mut self,
        tree: &GitTreeView<'_>,
        frontier: &[(Visit, Option<Arc<Step>>)],
    ) -> Result<HashMap<ObjectId, Arc<FileFacts>>, EvidenceError> {
        let wanted: BTreeSet<&ObjectId> = frontier
            .iter()
            .filter_map(|(visit, _)| tree.file(&visit.path))
            .filter(|file| file.kind == FileKind::File)
            .map(|file| &file.id)
            .collect();
        let mut found = HashMap::new();
        let mut unread = Vec::new();
        {
            let cache = facts_cache().lock().expect("the facts cache is never poisoned");
            for id in wanted {
                match cache.get(id) {
                    Some(facts) => {
                        found.insert(id.clone(), Arc::clone(facts));
                    }
                    None => unread.push(id.clone()),
                }
            }
        }
        for (id, bytes) in tree.read_blobs(&unread).await? {
            let Some(bytes) = bytes else {
                self.missing.insert(id);
                continue;
            };
            found.insert(id, Arc::new(read(&bytes)));
        }
        let mut cache = facts_cache().lock().expect("the facts cache is never poisoned");
        for id in unread {
            if let Some(facts) = found.get(&id) {
                cache.insert(id, Arc::clone(facts));
            }
        }
        Ok(found)
    }

    fn incomplete(
        &mut self,
        visit: &Visit,
        line: usize,
        test: Option<&String>,
        reason: &str,
        embeds: Option<String>,
        in_macro: bool,
    ) {
        let target = &mut self.targets[visit.target];
        let test_only = target.kind == TargetKind::Test || visit.requires_test.is_some() || test.is_some();
        target.incomplete.push(Incomplete {
            path: visit.path.clone(),
            line,
            reason: reason.to_owned(),
            test_only,
            embeds,
            in_macro,
        });
    }

    pub fn targets(&self) -> &[IndexedTarget] {
        &self.targets
    }

    /// Every route to `path`, from any package.
    pub fn routes(&self, path: &str) -> &[Route] {
        self.routes.get(path).map_or(&[], Vec::as_slice)
    }

    /// Every file some target compiles or embeds, sorted.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.routes.keys().map(String::as_str)
    }

    /// Whether some target compiles `path` as Rust source, whatever its name,
    /// rather than only embedding its text.
    pub fn is_source(&self, path: &str) -> bool {
        self.sources.contains(path)
    }

    /// The packages with a route to `path`.
    pub fn consumers(&self, path: &str) -> BTreeSet<&str> {
        self.routes(path).iter().map(|route| self.targets[route.target].package.as_str()).collect()
    }

    /// Source files a target compiles but the repository does not have.
    pub fn missing_objects(&self) -> &BTreeSet<ObjectId> {
        &self.missing
    }

    /// Whether only a test build follows `route`.
    pub fn is_test_route(&self, route: &Route) -> bool {
        self.targets[route.target].kind == TargetKind::Test || route.requires_test.is_some()
    }

    /// Why some target of `package` may compile files the index does not
    /// list; `None` when every one is known.
    pub fn incomplete_reason(&self, package: &str) -> Option<String> {
        if let Some(problem) = &self.workspace_problem {
            return Some(problem.clone());
        }
        match self.packages.get(package) {
            None => Some(format!("`{package}` is not a workspace member")),
            Some(Member { problem: Some(problem), .. }) => Some(problem.clone()),
            Some(_) => self
                .targets
                .iter()
                .filter(|target| target.package == package)
                .find_map(|target| target.incomplete.first())
                .map(Incomplete::to_string),
        }
    }

    /// What the file at `path` is to `package`.
    ///
    /// One known route in a shipped build decides, whatever else is unknown.
    /// Otherwise a package with an incomplete target could compile any file
    /// in its directory, and any file outside it that some workspace target
    /// compiles, so those are unknown.
    pub fn classify(&self, package: &str, path: &str) -> Classification {
        let routes = self.routes(path);
        let own: Vec<&Route> = routes.iter().filter(|route| self.targets[route.target].package == package).collect();
        if own.iter().any(|route| !self.is_test_route(route)) {
            return Classification::Shipped;
        }
        if let Some(reason) = self.incomplete_reason(package) {
            let reachable =
                self.packages.get(package).is_none_or(|member| is_under(path, &member.directory));
            if reachable || !routes.is_empty() {
                return Classification::Unknown(reason);
            }
        }
        if own.is_empty() { Classification::NotCompiled } else { Classification::TestOnly }
    }
}

impl RouteIndex {
    /// What `package` uses the file at `path` for. Unlike [`Self::classify`],
    /// an unresolved route is charged only to the target it is in, and only
    /// for a file it could name: one that hides a test build's input leaves
    /// that target's whole test binary as the answer, not the package.
    pub fn file_use(&self, package: &str, path: &str) -> FileUse {
        let member = self.packages.get(package);
        let problem = self.workspace_problem.clone().or_else(|| member?.problem.clone());
        match (self.used(package, path, Incomplete::may_hide), problem) {
            (used, None) => used,
            // A known route in a shipped build decides, whatever else is not.
            (FileUse::Shipped, Some(_)) => FileUse::Shipped,
            (_, Some(problem)) => FileUse::Unknown(problem),
        }
    }

    /// What each package that uses the file at `path` uses it for, when the
    /// file is not Rust source: an unresolved route counts only when its
    /// written path names files with this one's ending. One that could name
    /// anything says nothing about a document or a fixture, and counting it
    /// would affect its package by every edit in its directory.
    pub fn embedders(&self, path: &str) -> BTreeMap<&str, FileUse> {
        let routed = !self.routes(path).is_empty();
        let doubtful = self.targets.iter().filter(|target| target.incomplete.iter().any(|incomplete| incomplete.names(path)));
        let doubtful = doubtful.map(|target| target.package.as_str()).filter(|package| routed || self.houses(package, path));
        let packages: BTreeSet<&str> = self.consumers(path).into_iter().chain(doubtful).collect();
        packages.into_iter().map(|package| (package, self.used(package, path, Incomplete::names))).collect()
    }

    /// Whether `path` is in the package's directory, or the package is not a
    /// member whose directory is known.
    fn houses(&self, package: &str, path: &str) -> bool {
        self.packages.get(package).is_none_or(|member| is_under(path, &member.directory))
    }

    /// What `package` uses `path` for by its known routes and by the
    /// unresolved ones `counts` admits.
    fn used(&self, package: &str, path: &str, counts: fn(&Incomplete, &str) -> bool) -> FileUse {
        let mut tests: BTreeMap<usize, Option<String>> = BTreeMap::new();
        for route in self.routes(path).iter().filter(|route| self.targets[route.target].package == package) {
            if !self.is_test_route(route) {
                return FileUse::Shipped;
            }
            tests.insert(route.target, None);
        }
        let reachable = !self.routes(path).is_empty() || self.houses(package, path);
        let own = self.targets.iter().enumerate().filter(|(_, target)| target.package == package);
        for (at, target) in own.filter(|_| reachable) {
            for incomplete in target.incomplete.iter().filter(|incomplete| counts(incomplete, path)) {
                if !incomplete.test_only {
                    return FileUse::Unknown(incomplete.to_string());
                }
                tests.entry(at).or_default().get_or_insert_with(|| incomplete.to_string());
            }
        }
        if tests.is_empty() {
            return FileUse::NotCompiled;
        }
        FileUse::Tests(tests.into_iter().map(|(target, unresolved)| TestUse { target, unresolved }).collect())
    }

    /// The member packages' names and manifest directories, by name.
    pub fn packages(&self) -> impl Iterator<Item = (&str, &str)> {
        self.packages.iter().map(|(name, member)| (name.as_str(), member.directory.as_str()))
    }
}

/// Whether `path` is strictly inside `directory` (`""` is the root).
pub(super) fn is_under(path: &str, directory: &str) -> bool {
    directory.is_empty() || path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'))
}

impl Visit {
    fn route(&self) -> Route {
        Route { target: self.target, module: self.module.clone(), requires_test: self.requires_test.clone() }
    }
}

enum Found {
    Source(Visit),
    Data(String, Route),
}

/// The file a declaration names, by rustc's lookup rules.
fn follow(
    tree: &GitTreeView<'_>,
    package: &str,
    visit: &Visit,
    declaration: &Declaration,
) -> Result<Found, String> {
    let outside = || "a path outside the repository".to_owned();
    let mut module: Vec<&str> = visit.module.split("::").filter(|part| !part.is_empty()).collect();
    module.extend(declaration.inside.iter().map(|inline| inline.name.as_str()));
    let requires_test = visit.requires_test.clone().or_else(|| declaration.test.clone());
    if declaration.from_macro && visit.included {
        return Err("an include in a macro of an included file".to_owned());
    }
    let child = |path: String, module: &[&str], children: String| {
        Found::Source(Visit {
            target: visit.target,
            path,
            module: module.join("::"),
            requires_test: requires_test.clone(),
            children,
            included: matches!(declaration.what, What::Source(_)),
        })
    };
    let place = |place: &Place| match place {
        Place::Beside(path) => join(parent(&visit.path), path),
        Place::Package(path) => join(package, path),
    };
    match &declaration.what {
        What::Data(target) => {
            let path = place(target).ok_or_else(outside)?;
            if !tree.is_file(&path) {
                return Err(format!("embeds `{path}`, which is not a file at this commit"));
            }
            let route = Route { target: visit.target, module: module.join("::"), requires_test };
            Ok(Found::Data(path, route))
        }
        What::Source(target) => {
            let path = place(target).ok_or_else(outside)?;
            let children = parent(&path).to_owned();
            Ok(child(path, &module, children))
        }
        What::Module { name, path } => {
            // `#[path]` is relative to the file's own directory, or, inside an
            // inline module, to where that module's children would be.
            let inline = inline_directory(visit, &declaration.inside).ok_or_else(outside)?;
            module.push(name);
            if let Some(path) = path {
                let base = inline.unwrap_or_else(|| parent(&visit.path).to_owned());
                let path = join(&base, path).ok_or_else(outside)?;
                let children = parent(&path).to_owned();
                return Ok(child(path, &module, children));
            }
            let base = inline.unwrap_or_else(|| visit.children.clone());
            let directory = join(&base, name).ok_or_else(outside)?;
            let (flat, nested) = (format!("{directory}.rs"), format!("{directory}/mod.rs"));
            match (tree.is_file(&flat), tree.is_file(&nested)) {
                (true, false) => Ok(child(flat, &module, directory)),
                (false, true) => Ok(child(nested, &module, directory)),
                (true, true) => Err(format!("module `{name}` has two files")),
                (false, false) => Err(format!("module `{name}` has no file at this commit")),
            }
        }
    }
}

/// The directory children of the innermost inline module are looked up in;
/// `Some(None)` outside every inline module.
fn inline_directory(visit: &Visit, inside: &[Inline]) -> Option<Option<String>> {
    let mut directory: Option<String> = None;
    for inline in inside {
        let next = match (&inline.path, &directory) {
            (Some(path), None) => join(parent(&visit.path), path)?,
            (Some(path), Some(directory)) => join(directory, path)?,
            (None, None) => join(&visit.children, &inline.name)?,
            (None, Some(directory)) => join(directory, &inline.name)?,
        };
        directory = Some(next);
    }
    Some(directory)
}
