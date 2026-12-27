//! Whether linting a package on a developer's system checks what linting it
//! on Linux does.
//!
//! `cargo clippy -p PACKAGE --all-targets` sees the code the target selects.
//! It is the same code on two targets when every condition the package and
//! its workspace dependencies are compiled under comes to the same on both,
//! and their manifests select the same dependencies. Registry crates are
//! taken as the lockfile has them; their own source is not compared.
//! Whatever cannot be read well enough to say so refuses.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use evidence_client::git_inputs::routes::{
    CfgUse, Dependency, DependencyKind, Package, Resolved, TargetFacts, TargetKind, Workspace, cfg_uses, join,
};
use tree_hugger::blast_radius::snapshot::SnapshotView;

use crate::error::Result;
use crate::host::SourceTree;

const LINUX: &str = "x86_64-unknown-linux-gnu";

/// The environments whose lint may stand for Linux's, with their targets.
pub const SUPPLIERS: &[(&str, &str)] =
    &[("macos-latest", "aarch64-apple-darwin"), ("windows-latest", "x86_64-pc-windows-msvc")];

/// Whether a supplier's lint of a package stands for the Linux one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Eligible,
    /// One line naming the first thing that differs or is not understood.
    Refused(String),
}

/// Answers for one tree. What it learns of a file or package is kept, since
/// packages share most of their dependencies.
pub struct Portability<'a> {
    tree: &'a SourceTree,
    /// Loaded on first use; the inner `None` when a manifest is unavailable.
    workspace: Option<Option<Rc<Workspace>>>,
    sources: BTreeMap<&'a str, Vec<Source<'a>>>,
    uses: HashMap<&'a str, Rc<std::result::Result<Vec<CfgUse>, String>>>,
    files: HashMap<(&'a str, &'static str), Option<String>>,
    members: HashMap<(String, Role, &'static str), Rc<Member>>,
}

/// A Rust file some target of a package compiles.
struct Source<'a> {
    path: &'a str,
    /// The package's library compiles it for its dependents.
    for_dependents: bool,
}

/// How a package takes part in a lint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Role {
    /// Every target of it, tests included.
    Linted,
    /// Only its library.
    Dependency,
}

struct Member {
    refusal: Option<String>,
    /// The workspace packages it is built with, directly.
    dependencies: BTreeSet<String>,
}

#[derive(Clone, Copy)]
struct Supplier {
    label: &'static str,
    triple: &'static str,
    facts: &'static TargetFacts,
    linux: &'static TargetFacts,
}

impl Supplier {
    fn of(environment: &str) -> Option<Self> {
        let (name, triple) = *SUPPLIERS.iter().find(|(name, _)| *name == environment)?;
        let label = if name == "macos-latest" { "macOS" } else { "Windows" };
        Some(Self { label, triple, facts: TargetFacts::of(triple)?, linux: TargetFacts::of(LINUX)? })
    }

    /// `Ok(false)` when `condition` leaves out what it guards on both
    /// systems; `Err` says how they differ, or what is not understood.
    fn agree(
        &self,
        condition: &str,
        on: impl Fn(&TargetFacts) -> std::result::Result<Resolved, String>,
    ) -> std::result::Result<bool, String> {
        let unknown = |option| format!("{condition} uses `{option}`, whose value is not known");
        let (linux, native) = (on(self.linux).map_err(unknown)?, on(self.facts).map_err(unknown)?);
        if linux != native {
            return Err(format!("{condition} is {} on Linux and {} on {}", shown(&linux), shown(&native), self.label));
        }
        Ok(linux != Resolved::Always(false))
    }
}

fn shown(resolved: &Resolved) -> String {
    match resolved {
        Resolved::Always(value) => value.to_string(),
        Resolved::Depends(rest) => format!("undecided ({rest})"),
    }
}

impl<'a> Portability<'a> {
    pub fn new(tree: &'a SourceTree) -> Self {
        let routes = tree.routes();
        let mut sources: BTreeMap<&str, Vec<Source<'_>>> = BTreeMap::new();
        for path in routes.files().filter(|path| routes.is_source(path)) {
            let mut users: BTreeMap<&str, bool> = BTreeMap::new();
            for route in routes.routes(path) {
                let target = &routes.targets()[route.target];
                *users.entry(&target.package).or_default() |= is_library(target.kind) && route.requires_test.is_none();
            }
            for (package, for_dependents) in users {
                sources.entry(package).or_default().push(Source { path, for_dependents });
            }
        }
        Self { tree, workspace: None, sources, uses: HashMap::new(), files: HashMap::new(), members: HashMap::new() }
    }

    /// Whether linting `package` in `supplier`, an environment's name, stands
    /// for linting it on Linux. The package's own files are judged before its
    /// dependencies, each in sorted order, so a refusal is always the same.
    ///
    /// # Errors
    ///
    /// When the repository behind the tree cannot answer.
    pub fn verdict(&mut self, package: &str, supplier: &str) -> Result<Verdict> {
        let refused = |reason: String| Ok(Verdict::Refused(reason.replace(['\n', '\r'], " ")));
        let Some(supplier) = Supplier::of(supplier) else {
            return refused(format!("`{supplier}` does not supply lint for Linux"));
        };
        let Some(workspace) = self.workspace()? else {
            return refused("a workspace manifest is not available".to_owned());
        };
        if let Some(problem) = workspace.problems.first() {
            return refused(problem.clone());
        }
        let Some(linted) = workspace.packages.get(package) else {
            return refused(format!("`{package}` is not a workspace member"));
        };
        let linted = self.member(&workspace, linted, Role::Linted, supplier);
        if let Some(reason) = &linted.refusal {
            return refused(reason.clone());
        }
        let mut closure: BTreeMap<String, Rc<Member>> = BTreeMap::new();
        let mut pending: Vec<String> = linted.dependencies.iter().cloned().collect();
        while let Some(name) = pending.pop() {
            if name == package || closure.contains_key(&name) {
                continue;
            }
            let member = self.member(&workspace, &workspace.packages[&name], Role::Dependency, supplier);
            pending.extend(member.dependencies.iter().cloned());
            closure.insert(name, member);
        }
        let refusal = closure.iter().find_map(|(name, member)| Some((name, member.refusal.as_ref()?)));
        match refusal {
            Some((name, reason)) => refused(format!("{name} (a workspace dependency): {reason}")),
            None => Ok(Verdict::Eligible),
        }
    }

    fn workspace(&mut self) -> Result<Option<Rc<Workspace>>> {
        if self.workspace.is_none() {
            self.workspace = Some(self.tree.manifests()?.map(Rc::new));
        }
        Ok(self.workspace.clone().flatten())
    }

    fn member(&mut self, workspace: &Workspace, package: &Package, role: Role, supplier: Supplier) -> Rc<Member> {
        let key = (package.name.clone(), role, supplier.triple);
        if let Some(member) = self.members.get(&key) {
            return Rc::clone(member);
        }
        let (dependencies, manifest) = self.dependencies(workspace, package, role, supplier);
        let refusal = self.structure(package, role).or_else(|| self.source(package, role, supplier)).or(manifest);
        let member = Rc::new(Member { refusal, dependencies });
        self.members.insert(key, Rc::clone(&member));
        member
    }

    /// What keeps the package's code from being known at all.
    fn structure(&self, package: &Package, role: Role) -> Option<String> {
        if let Some(problem) = package.problems.first() {
            return Some(format!("{}: {problem}", manifest_path(package)));
        }
        // Both run while Cargo builds, and what they produce is compiled.
        for (kind, what) in [(TargetKind::BuildScript, "a build script"), (TargetKind::ProcMacro, "a procedural macro")] {
            if let Some(target) = package.targets.iter().find(|target| target.kind == kind) {
                return Some(format!("{}: {what} may generate different code on each system", target.root));
            }
        }
        let targets = self.tree.routes().targets().iter().filter(|target| target.package == package.name);
        targets
            .filter(|target| role == Role::Linted || is_library(target.kind))
            .flat_map(|target| &target.incomplete)
            .filter(|incomplete| incomplete.embeds.is_none() && (role == Role::Linted || !incomplete.test_only))
            .min()
            .map(|incomplete| format!("{incomplete}, so its code is not all known"))
    }

    /// The first condition in the package's files that is not the same on
    /// both systems.
    fn source(&mut self, package: &Package, role: Role, supplier: Supplier) -> Option<String> {
        let sources = self.sources.get(package.name.as_str())?;
        let paths: Vec<&'a str> = sources
            .iter()
            .filter(|source| role == Role::Linted || source.for_dependents)
            .map(|source| source.path)
            .collect();
        paths.into_iter().find_map(|path| self.file(path, supplier))
    }

    fn file(&mut self, path: &'a str, supplier: Supplier) -> Option<String> {
        if let Some(refusal) = self.files.get(&(path, supplier.triple)) {
            return refusal.clone();
        }
        let tree = self.tree;
        let uses = Rc::clone(self.uses.entry(path).or_insert_with(|| Rc::new(conditions(tree, path))));
        let refusal = match uses.as_ref() {
            Err(reason) => Some(reason.clone()),
            Ok(uses) => uses.iter().find_map(|found| {
                let reason = match &found.predicate {
                    None => format!("{} is a condition that cannot be read", found.text),
                    Some(predicate) => supplier.agree(&found.text, |target| predicate.on(target)).err()?,
                };
                Some(format!("{path}:{}: {reason}", found.line))
            }),
        };
        self.files.insert((path, supplier.triple), refusal.clone());
        refusal
    }

    /// The workspace packages `package` is built with on either system, and
    /// the first reason its manifest does not select the same on both.
    ///
    /// A `[target.…]` table must itself apply to both or neither, so tables
    /// that select one crate under two conditions are refused: they may ask
    /// for different versions, which [`Dependency`] does not hold.
    fn dependencies(
        &self,
        workspace: &Workspace,
        package: &Package,
        role: Role,
        supplier: Supplier,
    ) -> (BTreeSet<String>, Option<String>) {
        let mut members = BTreeSet::new();
        let mut refusals = BTreeSet::new();
        let compiled = |dependency: &&Dependency| match dependency.kind {
            DependencyKind::Normal => true,
            DependencyKind::Development => role == Role::Linted,
            // Only a build script uses these, and one refuses the package.
            DependencyKind::Build => false,
        };
        for dependency in package.dependencies.iter().filter(compiled) {
            if let Some(key) = &dependency.target {
                match supplier.agree(&format!("[target.'{key}']"), |target| target.applies(key)) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(reason) => {
                        let at = self.key_line(package, key).map_or(String::new(), |line| format!(":{line}"));
                        let name = &dependency.package;
                        refusals.insert(format!("{}{at}: {reason} (for `{name}`)", manifest_path(package)));
                    }
                }
            }
            let Some(path) = &dependency.path else { continue };
            match workspace.packages.get(&dependency.package).filter(|member| member.directory == *path) {
                Some(member) => {
                    members.insert(member.name.clone());
                }
                None => {
                    let reason = format!("`{}` at `{path}` is not a workspace member", dependency.package);
                    refusals.insert(format!("{}: {reason}, so its code is not known", manifest_path(package)));
                }
            }
        }
        (members, refusals.pop_first())
    }

    fn key_line(&self, package: &Package, key: &str) -> Option<usize> {
        let manifest = self.tree.read(&manifest_path(package)).ok()??;
        let at = String::from_utf8_lossy(&manifest).lines().position(|line| {
            let line = line.trim_start();
            line.starts_with("[target.") && line.contains(key)
        })?;
        Some(at + 1)
    }
}

fn is_library(kind: TargetKind) -> bool {
    matches!(kind, TargetKind::Lib | TargetKind::ProcMacro)
}

fn manifest_path(package: &Package) -> String {
    join(&package.directory, "Cargo.toml").unwrap_or_else(|| "Cargo.toml".to_owned())
}

fn conditions(tree: &SourceTree, path: &str) -> std::result::Result<Vec<CfgUse>, String> {
    let bytes = tree.read(path)?.ok_or_else(|| format!("{path}: no such file"))?;
    let source = String::from_utf8(bytes).map_err(|_| format!("{path}: not UTF-8"))?;
    cfg_uses(&source).map_err(|line| format!("{path}:{line}: unbalanced or unterminated source"))
}
